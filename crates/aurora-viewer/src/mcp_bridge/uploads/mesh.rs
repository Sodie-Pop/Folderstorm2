//! Mesh preparation uses the viewer's codecs and one-use server offers.
//! The worker gets local inputs. Only the network session keeps the uploader.
use super::*;
use crate::imports::{
    files,
    mesh::{self, Draft, LodSource},
    permissions::NextOwner,
};
use aurora_assets::{AssetError, import_mesh::Scene};
use aurora_net::inventory::mesh_upload;
use serde::Deserialize;
use std::{cell::Cell, path::Path, sync::Arc};

const LEVELS: [&str; 4] = ["lowest", "low", "medium", "high"];
const PHYSICS: [&str; 10] = [
    "convex", "lowest", "low", "medium", "high", "bounds", "file", "cube", "hexagon", "preset",
];
const FILL: [&str; 3] = ["flood", "surface", "raycast"];

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    file: PathBuf,
    name: Option<String>,
    #[serde(default)]
    description: String,
    model_limit: Option<u32>,
    timeout_secs: Option<u32>,
    scale: Option<f32>,
    textures: Option<bool>,
    skin: Option<bool>,
    joints: Option<bool>,
    lock_scale: Option<bool>,
    pelvis: Option<f32>,
    normals: Option<bool>,
    crease: Option<f32>,
    max_texture_dimension: Option<u32>,
    lossless_small: Option<bool>,
    #[serde(default)]
    lods: HashMap<String, Level>,
    #[serde(default)]
    physics: Physics,
    permissions: Option<NextOwner>,
    texture_folder_id: Option<Uuid>,
    #[serde(skip)]
    destination: Uuid,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Level {
    source: String,
    path: Option<PathBuf>,
    triangles: Option<usize>,
    error: Option<f32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Physics {
    source: Option<String>,
    path: Option<PathBuf>,
    decompose: Option<bool>,
    resolution: Option<u32>,
    max_hulls: Option<u32>,
    max_vertices: Option<u32>,
    tolerance: Option<f32>,
    fill_mode: Option<String>,
    retain: Option<f32>,
}

pub fn plan(call: &Pending, cx: &Ctx) -> Result<Planned, ToolError> {
    ready(cx)?;
    let mut args = call.arguments.clone();
    let folder = destination(&args, cx, actions::system(cx.inv, 6))?;
    let fields = args.as_object_mut().ok_or_else(|| invalid("expected mesh parameters"))?;
    fields.remove("folder_id");
    fields.remove("path");
    if let Some(p) = fields.get("permissions") {
        known(p, &["modify", "copy", "transfer", "share_group", "everyone_copy"])?;
    }
    let mut input: Input = serde_json::from_value(args).map_err(|e| invalid(format!("invalid mesh settings: {e}")))?;
    input.destination = folder;
    if let Some(id) = input.texture_folder_id {
        destination(&json!({"folder_id":id}), cx, None)?;
    }
    if input.permissions.is_some_and(|p| !p.copy && !p.transfer) {
        return Err(invalid("a next owner without Copy must keep Transfer"));
    }
    let file = input
        .file
        .file_name()
        .and_then(|p| p.to_str())
        .ok_or_else(|| invalid("a mesh file is required"))?;
    let summary = aurora_i18n::tr!("fs-mcp-ask-mesh-quote", file = receipts::clean(file, 64)).to_owned();
    Ok(Planned {
        work: Work::MeshPreview(Box::new(input)),
        summary,
        reply: json!({}),
        created: None,
    })
}

/// All external models, buffers and images count towards the same limit.
struct Reader {
    total: Cell<u64>,
    model_limit: u32,
}
impl Reader {
    fn bytes(&self, path: &Path) -> Result<Vec<u8>, String> {
        let path = scan::check_path(path)?;
        let data = scan::read(&path)?;
        let total = self.total.get() + data.len() as u64;
        self.total.set(total);
        if total > PLAN_BYTES_MAX {
            return Err("mesh files exceed the 128 MiB plan limit".into());
        }
        Ok(data)
    }

    fn scene(&self, path: &Path) -> Result<Draft, String> {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
        if !matches!(ext.as_str(), "dae" | "gltf" | "glb") {
            return Err("expected .dae, .gltf or .glb".into());
        }
        let data = self.bytes(path)?;
        let parent = path.parent().ok_or("missing mesh directory")?;
        let (scene, images) = files::mesh_scene_with(path, &data, false, None, self.model_limit, |uri, _| {
            let decoded = files::decode_uri(uri)?;
            if decoded.contains(':') || decoded.starts_with(['/', '\\']) {
                return Err(AssetError::invalid("mesh dependencies must be local relative paths"));
            }
            self.bytes(&parent.join(decoded)).map_err(AssetError::invalid)
        })
        .map_err(|e| e.to_string())?;
        Ok(Draft::new(scene, images))
    }
    fn extra(&self, path: Option<&Path>) -> Result<Arc<Scene>, String> {
        Ok(self.scene(path.ok_or("a model file path is required")?)?.scene)
    }
}

impl Input {
    fn configure(&self, draft: &mut Draft, reader: &Reader, prefs: &crate::imports::Preferences) -> Result<(), String> {
        let o = &mut draft.options;
        o.scale = self.scale.unwrap_or(o.scale);
        o.skin = self
            .skin
            .unwrap_or(o.skin && prefs.mesh_auto_weights && draft.inspector.avatar.valid());
        o.joints = self.joints.unwrap_or(false);
        o.lock_scale = self.lock_scale.unwrap_or(false);
        o.pelvis = self.pelvis.unwrap_or(o.pelvis);
        o.textures = self.textures.unwrap_or(o.textures);
        o.normals = self.normals.unwrap_or(o.normals);
        o.crease = self.crease.unwrap_or(o.crease);
        if (o.skin && !draft.inspector.avatar.valid()) || (o.joints && !o.skin) || (o.lock_scale && !o.joints) {
            return Err("skin requires valid weights, joints require skin, and lock_scale requires joints".into());
        }
        if !(-3.0..=3.0).contains(&o.pelvis) || !(0.0..=180.0).contains(&o.crease) {
            return Err("pelvis must be -3 to 3 and crease 0 to 180 degrees".into());
        }
        let physics = &self.physics;
        let source = physics.source.as_deref().unwrap_or("convex");
        o.physics_source = PHYSICS.iter().position(|s| *s == source).ok_or("unknown physics source")? as i32 - 1;
        if source == "file" || source == "preset" {
            let path = physics
                .path
                .as_deref()
                .or_else(|| (source == "preset" && !prefs.mesh_physics_preset.is_empty()).then(|| Path::new(&prefs.mesh_physics_preset)));
            draft.physics_file = Some(reader.extra(path)?);
        } else if physics.path.is_some() {
            return Err("a physics path requires source file or preset".into());
        }
        o.decompose = physics.decompose.unwrap_or(false);
        o.resolution = physics.resolution.unwrap_or(o.resolution);
        o.max_hulls = physics.max_hulls.unwrap_or(o.max_hulls);
        o.max_vertices = physics.max_vertices.unwrap_or(o.max_vertices);
        o.tolerance = physics.tolerance.unwrap_or(o.tolerance);
        o.retain = physics.retain.unwrap_or(o.retain);
        o.fill_mode = FILL
            .iter()
            .position(|m| *m == physics.fill_mode.as_deref().unwrap_or("flood"))
            .ok_or("unknown fill_mode")? as u32;
        if !(200_000..=2_000_000).contains(&o.resolution)
            || !(1..=256).contains(&o.max_hulls)
            || !(3..=256).contains(&o.max_vertices)
            || !(0.0001..=99.0).contains(&o.tolerance)
            || !(0.01..=1.0).contains(&o.retain)
        {
            return Err("physics settings are outside the mesh uploader limits".into());
        }
        draft.upload_timeout = self.timeout_secs.unwrap_or_else(|| prefs.mesh_upload_timeout.clamp(1, 36000));
        if !(1..=36000).contains(&draft.upload_timeout) {
            return Err("timeout_secs must be 1 to 36000".into());
        }
        if prefs.mesh_reliable_default {
            for lod in &mut draft.lods[..3] {
                lod.source = LodSource::Reliable;
            }
        }
        let minimum = mesh::minimum_lod_triangles(&draft.scene);
        let maximum = draft.lods[3].triangles;
        for (name, spec) in &self.lods {
            let index = LEVELS.iter().position(|s| s == name).ok_or("unknown LOD level")?;
            let lod = &mut draft.lods[index];
            lod.source = match spec.source.as_str() {
                "above" if index < 3 => LodSource::Above,
                "legacy" => LodSource::Legacy,
                "reliable" => LodSource::Reliable,
                "file" => {
                    if index < 3 || spec.path.is_some() {
                        lod.file = Some(reader.extra(spec.path.as_deref())?);
                        lod.path = spec.path.clone();
                    }
                    LodSource::File
                }
                _ => return Err("invalid LOD source for this level".into()),
            };
            if spec.path.is_some() && lod.source != LodSource::File {
                return Err("only file LODs take a path".into());
            }
            if (spec.error.is_some() || spec.triangles.is_some()) && !matches!(lod.source, LodSource::Legacy | LodSource::Reliable) {
                return Err("only generated LODs take triangle or error targets".into());
            }
            if let Some(error) = spec.error {
                if spec.triangles.is_some() || !(0.0..=1.0).contains(&error) {
                    return Err("use triangles or an error fraction from 0 to 1".into());
                }
                lod.error_mode = true;
                lod.error = error;
            }
            if let Some(triangles) = spec.triangles {
                if !(minimum..=maximum).contains(&triangles) {
                    return Err(format!("triangles must be {minimum} to {maximum}"));
                }
                lod.triangles = triangles;
            }
        }
        Ok(())
    }

    fn prepare(self, mut prefs: crate::imports::Preferences) -> Result<Prepared, String> {
        let reader = Reader {
            total: Cell::new(0),
            model_limit: self.model_limit.unwrap_or(prefs.mesh_model_limit),
        };
        let mut draft = reader.scene(&self.file)?;
        self.configure(&mut draft, &reader, &prefs)?;
        let name = scan::item_name(self.name.as_deref().or_else(|| self.file.file_stem()?.to_str()).unwrap_or_default())?;
        if name.len() > 63 || self.description.len() > 127 || !crate::text_validation::Policy::PrintableNoPipe.accepts(&self.description) {
            return Err("mesh name or description is invalid (63 and 127 bytes max)".into());
        }
        if let Some(p) = self.permissions {
            prefs.permissions_by_type.mesh = Some(p);
        }
        let rights = prefs.permissions_for(Kind::Mesh);
        let mut effective = prefs.next_owner_for(Kind::Mesh);
        effective.share_group = Some(rights.group != 0);
        effective.everyone_copy = Some(rights.everyone != 0);
        let mut texture = prefs.texture();
        if let Some(n) = self.max_texture_dimension {
            if !TEXTURE_DIMENSIONS.contains(&n) {
                return Err("texture size must be 1024 or 2048".into());
            }
            texture.max_width = n;
            texture.max_height = n;
        }
        texture.lossless_small = self.lossless_small.unwrap_or(texture.lossless_small);
        let prepared = mesh::prepare(&draft).map_err(|e| e.to_string())?;
        let request = mesh::request(
            &draft,
            &prepared,
            self.destination,
            self.texture_folder_id.unwrap_or(self.destination),
            &name,
            &self.description,
            rights,
            texture,
        )
        .map_err(|e| e.to_string())?;
        let bytes = (request.query.len() + request.resources.len()) as u64;
        if bytes > PLAN_BYTES_MAX {
            return Err("prepared mesh exceeds the 128 MiB plan limit".into());
        }
        let mut levels = json!({});
        for (i, level) in LEVELS.iter().enumerate() {
            let triangles: usize = prepared.lods.iter().filter_map(|row| row[i].as_ref()).map(|m| m.triangles()).sum();
            levels[*level] = json!({"source":draft.lods[i].source,"triangles":triangles});
        }
        let settings = json!({
            "options": draft.options,
            "lods": levels,
            "physics_source": PHYSICS[(draft.options.physics_source + 1) as usize],
            "dimensions": draft.dimensions_and_limit().0.to_array(),
            "instances": draft.scene.instances.len(),
            "model_limit": reader.model_limit,
            "timeout_secs": draft.upload_timeout,
            "max_texture_dimension": texture.max_width,
            "lossless_small": texture.lossless_small,
            "permissions": effective,
            "texture_folder_id": request.texture_folder
        });
        let scan = Scan {
            file: self.file.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            name,
            folder: vec![],
            bytes,
            sha256: scan::hash(&request.resources),
            kind: Kind::Mesh,
            source: None,
            size: (0, 0),
            seconds: None,
        };
        Ok(Prepared {
            request,
            scan,
            settings,
            rights,
            custom: self.permissions.is_some(),
        })
    }
}

struct Prepared {
    request: mesh_upload::Request,
    scan: Scan,
    settings: Value,
    rights: upload::Permissions,
    custom: bool,
}

pub(super) struct Offer {
    pub token: Uuid,
    pub settings: Value,
    pub custom: bool,
    pub demo: upload::Request,
    pub textures: Uuid,
}

pub(super) struct Wait {
    call: Pending,
    deadline: Instant,
    state: State,
}
enum State {
    Preparing(Receiver<Result<Prepared, String>>),
    Pricing {
        request: Uuid,
        prepared: Box<Prepared>,
        answer: Option<Result<mesh_upload::Quote, upload::Error>>,
    },
}

impl Uploads {
    pub fn start_mesh(&mut self, call: Pending, input: Input, prefs: crate::imports::Preferences) {
        if self.mesh_wait.is_some() {
            return call.answer(Err(err(ErrorCode::Busy, "another mesh is being quoted")));
        }
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let spawned = std::thread::Builder::new().name("mcp-mesh".into()).spawn(move || {
            let _ = tx.send(input.prepare(prefs));
        });
        if spawned.is_err() {
            return call.answer(Err(err(ErrorCode::Internal, "mesh worker could not start")));
        }
        self.mesh_wait = Some(Wait {
            call,
            deadline: Instant::now() + folderstorm_mcp_bridge::protocol::uploads::EXECUTE_WAIT,
            state: State::Preparing(rx),
        });
    }

    pub fn mesh_quoted(&mut self, id: Uuid, result: &Result<mesh_upload::Quote, upload::Error>) -> bool {
        if let Some(Wait {
            state: State::Pricing { request, answer, .. },
            ..
        }) = &mut self.mesh_wait
            && *request == id
        {
            *answer = Some(result.clone());
            return true;
        }
        false
    }

    pub(super) fn stop_mesh(&mut self, reason: ToolError) {
        if let Some(wait) = self.mesh_wait.take() {
            if let State::Pricing {
                answer: Some(Ok(quote)), ..
            } = wait.state
            {
                self.acts.push(Act::DiscardMesh(quote.token));
            }
            wait.call.answer(Err(reason));
        }
    }

    pub(super) fn tick_mesh(&mut self, cx: &Ctx, permissions: &Permissions, now: Instant) {
        let Some(wait) = self.mesh_wait.as_ref() else { return };
        let custom = wait.call.arguments.get("permissions").is_some();
        let decision = permissions.decide_all([Class::Upload, Class::Read].into_iter().chain(custom.then_some(Class::NextOwner)));
        if decision == Decision::Refuse || (decision == Decision::Ask && !wait.call.ask) || ready(cx).is_err() {
            return self.stop_mesh(not_allowed("mesh upload permission or login changed"));
        }
        if now >= wait.deadline {
            return self.stop_mesh(err(ErrorCode::Timeout, "mesh quote timed out"));
        }
        let Some(mut wait) = self.mesh_wait.take() else { return };
        match &mut wait.state {
            State::Preparing(rx) => match rx.try_recv() {
                Ok(Ok(prepared)) => {
                    let upload = prepared.request.clone();
                    for folder in [upload.folder, upload.texture_folder] {
                        if let Err(reason) = destination(&json!({"folder_id":folder}), cx, None) {
                            return wait.call.answer(Err(reason));
                        }
                    }
                    let request = Uuid::new_v4();
                    wait.state = State::Pricing {
                        request,
                        prepared: Box::new(prepared),
                        answer: None,
                    };
                    self.acts.push(Act::QuoteMesh { request, upload });
                }
                Ok(Err(reason)) => return wait.call.answer(Err(invalid(receipts::clean(&reason, 240)))),
                Err(TryRecvError::Disconnected) => return wait.call.answer(Err(err(ErrorCode::Internal, "mesh worker stopped"))),
                Err(TryRecvError::Empty) => {}
            },
            State::Pricing { prepared, answer, .. } => {
                if let Some(result) = answer.take() {
                    let quote = match result {
                        Ok(q) if q.cost >= 0 && !q.token.is_nil() => q,
                        Ok(_) => return wait.call.answer(Err(err(ErrorCode::Failed, "invalid mesh quote"))),
                        Err(e) => return wait.call.answer(Err(err(ErrorCode::Failed, receipts::clean(&e.to_string(), 200)))),
                    };
                    let request = &prepared.request;
                    let demo = upload::Request {
                        kind: Kind::Mesh,
                        folder: request.folder,
                        name: request.name.clone(),
                        description: request.description.clone(),
                        permissions: prepared.rights,
                        expected_cost: quote.cost,
                        data: vec![1],
                    };
                    let mut settings = prepared.settings.clone();
                    settings["metrics"] = metrics(&quote.data);
                    let plan = Plan {
                        id: format!("up-{}", Uuid::new_v4().simple()),
                        destination: request.folder,
                        root: None,
                        files: vec![File {
                            scan: prepared.scan.clone(),
                            price: quote.cost,
                        }],
                        folders: Vec::new(),
                        total: quote.cost,
                        rules: self.rules(1024),
                        thumbnail: None,
                        created: now,
                        used: None,
                        mesh: Some(Offer {
                            token: quote.token,
                            settings,
                            custom: prepared.custom,
                            demo,
                            textures: request.texture_folder,
                        }),
                    };
                    let answer = self.preview_answer(&plan, cx, decision);
                    self.keep(plan, now);
                    return wait.call.answer(Ok(answer));
                }
            }
        }
        self.mesh_wait = Some(wait);
    }
}

// The network layer has already whitelisted the numeric cost fields.
fn metrics(data: &aurora_llsd::Llsd) -> Value {
    use aurora_llsd::Llsd;
    match data {
        Llsd::Map(map) => Value::Object(map.iter().map(|(k, v)| (k.clone(), metrics(v))).collect()),
        Llsd::Real(n) => json!(n),
        Llsd::Integer(n) => json!(n),
        _ => Value::Null,
    }
}
