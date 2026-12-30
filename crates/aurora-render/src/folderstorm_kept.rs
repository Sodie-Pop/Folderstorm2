//! Folderstorm: a texture chain the staging pool had no room for, kept in
//! memory in the format it goes to the GPU in. A child of `upload.rs` (one
//! `#[path]` line there).
//!
//! When every staging chunk is in use, a job waits [`STAGE_WAIT`](super) at
//! most, then keeps its data for the main thread
//! ([`StagingPool::stage`](super::StagingPool::stage)). For a texture that
//! data was its RGBA8 levels: the BC7 chain the job had just made, or just
//! read from the disk cache, was dropped, and four times the bytes were
//! written, then held in video memory until the texture was loaded again.
//! It happens when many textures arrive at once, sooner on a card with the
//! small pool, and always for a chain larger than a chunk.
//!
//! Kept here, the chain is copied into a buffer of its own when its turn
//! comes, within the frame's upload budget as any direct write.

use super::{Staged, StagedTexture, StagingPool, TexelFormat, align, level_layout, write_level_rows};
use std::sync::OnceLock;

/// Where the levels of a [`StagedTexture`] are.
#[derive(Debug)]
pub enum TextureData {
    /// In the staging pool.
    Staged(Staged),
    /// In memory, at the same layout.
    Kept(Kept),
}

pub struct Kept {
    bytes: Vec<u8>,
    /// Made when the texture's turn comes ([`TextureData::give_buffer`]).
    buffer: OnceLock<wgpu::Buffer>,
}

impl std::fmt::Debug for Kept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Kept({} bytes)", self.bytes.len())
    }
}

impl TextureData {
    /// [`Staged::is_from`]; memory belongs to no device.
    pub fn is_from(&self, pool: &StagingPool) -> bool {
        match self {
            TextureData::Staged(s) => s.is_from(pool),
            TextureData::Kept(_) => true,
        }
    }

    /// [`Staged::ready`]; memory always is.
    pub fn ready(&self) -> bool {
        match self {
            TextureData::Staged(s) => s.ready(),
            TextureData::Kept(_) => true,
        }
    }

    /// Kept in memory: a direct write, for the counts.
    pub fn is_kept(&self) -> bool {
        matches!(self, TextureData::Kept(_))
    }

    /// The memory of a kept chain (empty for a staged one), for the caller
    /// to free away from the main thread.
    pub fn take_kept(&mut self) -> Vec<u8> {
        match self {
            TextureData::Staged(_) => Vec::new(),
            TextureData::Kept(k) => std::mem::take(&mut k.bytes),
        }
    }

    /// Before the copies are recorded: false when the memory refused the
    /// buffer of a kept chain.
    pub(crate) fn give_buffer(&self, device: &wgpu::Device) -> bool {
        let TextureData::Kept(k) = self else { return true };
        if k.buffer.get().is_some() {
            return true;
        }
        match crate::gpu_alloc::try_buffer_init(device, "streaming kept", &k.bytes, wgpu::BufferUsages::COPY_SRC) {
            Ok(buffer) => k.buffer.set(buffer).is_ok(),
            Err(e) => {
                log::debug!("streaming: {} bytes kept in memory got no buffer: {e}", k.bytes.len());
                false
            }
        }
    }

    /// What the copies read, and where the first level starts in it; None
    /// for a kept chain without its buffer.
    pub(super) fn source(&self) -> Option<(wgpu::Buffer, u64)> {
        match self {
            TextureData::Staged(s) => Some((s.buffer().clone(), s.offset)),
            TextureData::Kept(k) => k.buffer.get().map(|b| (b.clone(), 0)),
        }
    }
}

impl StagedTexture {
    /// [`with_format`](Self::with_format), or the levels kept in memory in
    /// the same format when the pool has no room for them. None when the
    /// data does not fit the sizes.
    pub fn staged_or_kept(pool: &StagingPool, format: TexelFormat, mips: &[(u32, u32, impl AsRef<[u8]>)]) -> Option<Self> {
        Self::with_format(pool, format, mips).or_else(|| Self::kept(format, mips))
    }

    fn kept(format: TexelFormat, mips: &[(u32, u32, impl AsRef<[u8]>)]) -> Option<Self> {
        let usable = mips.iter().all(|(w, h, d)| d.as_ref().len() as u64 >= format.level_bytes(*w, *h));
        if mips.is_empty() || !usable || !format.fits(mips[0].0, mips[0].1) {
            return None;
        }
        let (levels, size) = level_layout(format, mips.iter().map(|m| (m.0, m.1)));
        let data = mips.iter().map(|m| m.2.as_ref());
        let mut bytes = vec![0u8; align(size.max(4)) as usize];
        write_level_rows(&mut wgpu::WriteOnly::from(bytes.as_mut_slice()), format, &levels, data);
        Some(StagedTexture {
            format,
            levels,
            data: TextureData::Kept(Kept {
                bytes,
                buffer: OnceLock::new(),
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 16 × 8 BC7 chain, each level's blocks filled with a value.
    fn chain() -> Vec<(u32, u32, Vec<u8>)> {
        [(16u32, 8u32), (8, 4), (4, 2), (2, 1), (1, 1)]
            .into_iter()
            .zip(1u8..)
            .map(|((w, h), v)| (w, h, vec![v; TexelFormat::Bc7.level_bytes(w, h) as usize]))
            .collect()
    }

    #[test]
    fn folderstorm_kept_chain_has_the_staged_layout() {
        let chain = chain();
        let mut kept = StagedTexture::kept(TexelFormat::Bc7, &chain).expect("kept");
        let (levels, size) = level_layout(TexelFormat::Bc7, chain.iter().map(|l| (l.0, l.1)));
        assert_eq!((kept.format, &kept.levels), (TexelFormat::Bc7, &levels));
        assert!(kept.data.is_kept() && kept.data.ready());
        assert!(kept.data.source().is_none(), "no buffer before its turn");
        let bytes = kept.data.take_kept();
        assert_eq!(bytes.len() as u64, align(size));
        for (l, (_, _, data)) in levels.iter().zip(&chain) {
            assert_eq!(bytes[l.offset as usize], data[0]);
        }
        // level 0 of 16 × 8: two rows of four blocks, each in its own row
        assert_eq!(&bytes[..64], &[1; 64]);
        assert_eq!(&bytes[64..256], &[0; 192]);
        assert_eq!(&bytes[256..320], &[1; 64]);
        assert!(kept.data.take_kept().is_empty());
    }

    #[test]
    fn folderstorm_kept_upload_budget_follows_the_selected_levels() {
        let chain = chain();
        let mut kept = StagedTexture::kept(TexelFormat::Bc7, &chain).expect("kept");
        let bytes = |levels: &[(u32, u32, Vec<u8>)]| levels.iter().map(|l| l.2.len() as u64).sum::<u64>();
        assert_eq!(kept.bytes(), bytes(&chain));
        // PendingUpload::fit_memory may drop finer levels before the upload.
        kept.levels.drain(..1);
        assert_eq!(kept.bytes(), bytes(&chain[1..]));
    }

    #[test]
    fn folderstorm_kept_refuses_what_staging_refuses() {
        assert!(StagedTexture::kept(TexelFormat::Bc7, &[] as &[(u32, u32, &[u8])]).is_none());
        assert!(StagedTexture::kept(TexelFormat::Bc7, &[(16, 16, &[0; 16])]).is_none(), "short data");
        assert!(
            StagedTexture::kept(TexelFormat::Bc7, &[(6, 6, &[0; 64])]).is_none(),
            "not whole blocks"
        );
    }

    /// Needs a GPU: `cargo test --workspace --profile ci folderstorm_kept -- --ignored`.
    #[test]
    #[ignore]
    fn folderstorm_kept_chain_reaches_the_gpu_when_the_pool_is_full() {
        let _gpu = crate::test_gpu::lock();
        let instance = wgpu::Instance::default();
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("no GPU adapter: skipped");
            return;
        };
        if !adapter.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC) {
            eprintln!("no BC7: skipped");
            return;
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: wgpu::Features::TEXTURE_COMPRESSION_BC,
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .expect("GPU device");
        let mut uploads = super::super::UploadQueue::new(&device, true);
        // every chunk taken, as while their copies wait for their turn
        let mut held = Vec::new();
        while let Some(s) = uploads.pool().try_stage(uploads.pool().max_region_bytes(), |_| {}) {
            held.push(s);
        }
        assert!(!held.is_empty());
        let chain = chain();
        let texture = StagedTexture::staged_or_kept(uploads.pool(), TexelFormat::Bc7, &chain).expect("a chain");
        assert!(texture.data.is_kept(), "no room: kept");

        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let gpu = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: 16,
                height: 8,
                depth_or_array_layers: 2,
            },
            mip_level_count: chain.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TexelFormat::Bc7.wgpu(),
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        assert!(texture.data.give_buffer(&device));
        uploads.copy_to_layer(&device, &texture, &gpu, 1, chain.len() as u32);
        let mut frame = uploads.take_frame();
        queue.submit(frame.take_commands());

        // level 0 of layer 1 read back
        let read = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: crate::readback::readback_size(512),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &gpu,
                mip_level: 0,
                origin: wgpu::Origin3d { x: 0, y: 0, z: 1 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &read,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256),
                    rows_per_image: Some(2),
                },
            },
            wgpu::Extent3d {
                width: 16,
                height: 8,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        read.map_async(wgpu::MapMode::Read, .., |r| r.expect("mapped"));
        device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        let view = read.get_mapped_range(..).expect("mapped range");
        assert_eq!(&view[..64], &[1; 64]);
        assert_eq!(&view[256..320], &[1; 64]);
        drop(view);
        assert!(pollster::block_on(validation.pop()).is_none());
    }
}
