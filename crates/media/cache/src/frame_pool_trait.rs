use ngpu::api::{Device, SubmissionIndex, Texture};
use zexium_media_core::{NeoFramePool, PixelFormat, PoolError, PooledTexture};

use super::zexium_media_cache::NeoMediaCache;

impl NeoFramePool for NeoMediaCache {
    fn acquire(
        &self,
        format: PixelFormat,
        width: u32,
        height: u32,
    ) -> Result<PooledTexture, PoolError> {
        self.acquire_for_write(format, width, height)
    }

    fn release(&self, id: u64) {
        let mut pools = self.pools.lock().expect("pools mutex poisoned");
        for pool in pools.values_mut() {
            pool.release_free(id);
        }
    }

    unsafe fn finalize_write(
        &self,
        _device: &Device,
        pooled: PooledTexture,
        submission: Option<SubmissionIndex>,
    ) -> Result<Texture, PoolError> {
        let mut pools = self.pools.lock().expect("pools mutex poisoned");
        for pool in pools.values_mut() {
            if pool.slots.iter().any(|s| s.matches(pooled.id)) {
                return pool.finalize_write(pooled, submission);
            }
        }
        Err(PoolError::Exhausted)
    }
}
