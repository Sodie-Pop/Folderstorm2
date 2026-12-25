//! Folderstorm: two details of the texture uploads
//! (`folderstorm/reviews/rendering-frame-time.md`, findings 1 and 13).
//! A child of `textures.rs` (one `#[path]` line there).

use super::texture_cache::Cached;
use super::{AlphaKind, StagedTexture, StagingPool, TexelFormat};

/// The staged chain of a texture. Without room in the pool, BC7 blocks are
/// kept as they are for the main thread (`folderstorm_kept`), and RGBA8
/// levels left to the caller (None), which has them already.
pub(super) fn stage(pool: &StagingPool, format: TexelFormat, levels: &[(u32, u32, &[u8])]) -> Option<StagedTexture> {
    match format {
        TexelFormat::Bc7 => StagedTexture::staged_or_kept(pool, format, levels),
        _ => StagedTexture::with_format(pool, format, levels),
    }
}

/// The level of a chain from the disk cache that Aurora Weather's foliage
/// classifier reads at the upload (`jobs::classify_foliage`), as RGBA8 like
/// the levels a decode keeps. Without it a texture seen again was never
/// taken as foliage. Nothing for an opaque one: it has no holes to look at.
pub(super) fn foliage_mips(cached: &Cached) -> Vec<(u32, u32, Vec<u8>)> {
    if cached.alpha == AlphaKind::Opaque {
        return Vec::new();
    }
    super::super::jobs::foliage_level(&cached.levels)
        .map(|(px, w, h)| (w, h, px))
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::texture_cache;
    use super::*;
    use uuid::Uuid;

    #[test]
    fn folderstorm_cached_textures_bring_the_foliage_level() {
        // green leaves: every other texel clear
        let leaf = |i: usize| {
            if i.is_multiple_of(2) {
                [60, 110, 30, 255]
            } else {
                [60, 110, 30, 0]
            }
        };
        let rgba: Vec<u8> = (0..256 * 256).flat_map(|i| leaf(i % 256 / 4 + i / 256 / 4)).collect();
        let mips = aurora_render::build_mips(256, 256, rgba, 16);
        let cached = |alpha| Cached {
            info: aurora_assets::J2kInfo {
                width: 256,
                height: 256,
                components: 4,
                levels: 5,
            },
            finest: 0,
            discard: 0,
            alpha,
            alpha_channel: true,
            pick_mask: None,
            levels: aurora_render::bc7::encode_chain(&mips, true).expect("compressible"),
        };
        let kept = foliage_mips(&cached(AlphaKind::Mask));
        // one level, of 64 px or less, as RGBA8 like those a decode keeps
        assert_eq!(
            kept.iter().map(|m| (m.0, m.1, m.2.len())).collect::<Vec<_>>(),
            [(64, 64, 64 * 64 * 4)]
        );
        let (px, w, h) = super::super::super::jobs::foliage_level(&kept).expect("a level");
        assert!(super::super::super::jobs::classify_foliage(&px, w, h));
        assert!(foliage_mips(&cached(AlphaKind::Opaque)).is_empty());
    }

    /// The whole way of a texture seen again: its file, the job, the upload's
    /// levels (without a pool the job answers with the JPEG 2000 data).
    #[test]
    fn folderstorm_a_cached_chain_reads_back_with_its_alpha_class() {
        let dir = std::env::temp_dir().join(format!("folderstorm-uploads-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("test folder");
        let path = dir.join("leaf.bc7");
        let mips = aurora_render::build_mips(128, 128, [60, 110, 30, 200].repeat(128 * 128), 16);
        let blocks = aurora_render::bc7::encode_chain(&mips, true).expect("compressible");
        let meta = texture_cache::Meta {
            info: aurora_assets::J2kInfo {
                width: 128,
                height: 128,
                components: 4,
                levels: 5,
            },
            discard: 0,
            alpha: AlphaKind::Blend,
            alpha_channel: true,
        };
        std::fs::write(&path, texture_cache::encode(&meta, None, &blocks).expect("file")).expect("written");
        let read = texture_cache::read(&path, 1);
        std::fs::remove_dir_all(&dir).expect("removed");
        let Some(texture_cache::Transcoded::Bc7(cached)) = read else {
            panic!("not read back");
        };
        let kept = foliage_mips(&cached);
        assert_eq!((kept.len(), kept[0].0), (1, 64));
        assert!(kept[0].2.chunks(4).all(|p| p[3].abs_diff(200) <= 2), "the alpha of the blocks");
    }
    /// Needs a GPU: `cargo test --workspace --profile ci folderstorm_uploads -- --ignored`.
    /// A cached texture read while the staging memory is full comes back as
    /// its blocks: not as a file to decode again, nor in RGBA8.
    #[test]
    #[ignore]
    fn folderstorm_uploads_keep_the_blocks_when_the_pool_is_full() {
        use aurora_render::wgpu;
        /// (wgpu's answers are ready at once on a computer)
        fn now<T>(f: impl Future<Output = T>) -> T {
            match std::pin::pin!(f).poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) {
                std::task::Poll::Ready(v) => v,
                std::task::Poll::Pending => panic!("not ready"),
            }
        }
        let instance = wgpu::Instance::default();
        let Ok(adapter) = now(instance.request_adapter(&Default::default())) else {
            eprintln!("no GPU adapter: skipped");
            return;
        };
        let (device, _queue) = now(adapter.request_device(&Default::default())).expect("GPU device");
        let pool = StagingPool::new(&device, true);
        let mut held = Vec::new();
        while let Some(s) = pool.try_stage(pool.max_region_bytes(), |_| {}) {
            held.push(s);
        }
        assert!(!held.is_empty());

        let dir = std::env::temp_dir().join(format!("folderstorm-full-pool-{}", Uuid::new_v4()));
        let id = Uuid::from_u128(0xf0);
        let path = super::super::TextureStreamer::transcoded_path(&dir, &id);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("test folder");
        let mips = aurora_render::build_mips(256, 256, [60, 110, 30, 200].repeat(256 * 256), 16);
        let blocks = aurora_render::bc7::encode_chain(&mips, true).expect("compressible");
        let meta = texture_cache::Meta {
            info: aurora_assets::J2kInfo {
                width: 256,
                height: 256,
                components: 4,
                levels: 5,
            },
            discard: 0,
            alpha: AlphaKind::Blend,
            alpha_channel: true,
        };
        std::fs::write(&path, texture_cache::encode(&meta, None, &blocks).expect("file")).expect("written");
        let request = super::super::CacheRead::new(id, 0, true, &super::super::tests::entry(None, 0.0));
        let result = super::super::read_job(&dir, &request, Some(&pool));
        std::fs::remove_dir_all(&dir).expect("removed");
        let super::super::JobResult::TextureTranscoded { texture, .. } = result else {
            panic!("not taken from the compressed cache");
        };
        let super::super::JobResult::Texture { staged, mips: small, .. } = *texture else {
            panic!("not a texture");
        };
        let staged = staged.expect("a chain");
        assert!(staged.data.is_kept() && staged.format == TexelFormat::Bc7);
        assert_eq!(staged.levels.len(), blocks.len());
        assert_eq!(small.len(), 1, "the foliage classifier's level");

        // the same with a texture just decoded; RGBA8 is left as it was
        let levels: Vec<(u32, u32, &[u8])> = blocks.iter().map(|(w, h, d)| (*w, *h, d.as_slice())).collect();
        assert!(stage(&pool, TexelFormat::Bc7, &levels).expect("a chain").data.is_kept());
        let levels: Vec<(u32, u32, &[u8])> = mips.iter().map(|(w, h, d)| (*w, *h, d.as_slice())).collect();
        assert!(stage(&pool, TexelFormat::Rgba8, &levels).is_none());
    }
}
