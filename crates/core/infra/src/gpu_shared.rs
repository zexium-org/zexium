//! 共有GPUデバイス（段5: wgpu → ngpu）。
//!
//! ホスト所有の ngpu `Device`/`Queue` を1組だけ生成し、
//! プラグインへは生ポインタではなく `AcceleratorHandleV2`
//! （backend種別＋ホスト側 import/export テーブルID）で通知する。
//! テクスチャ受け渡しは外部ハンドル（dma-buf / Win32Shared /
//! IOSurface）と外部フェンス経由のみで、生キューへの直接submitは
//! させない（設計は `zexium-ephekta` のモジュールdoc参照）。
//!
//! 旧wgpu経路にあったLinux手動 `VkDevice` 生成
//! （`VK_EXT_queue_family_foreign` 等の追加拡張有効化）は廃止した。
//! 外部メモリ／外部セマフォの有効化は ngpu バックエンド側の責務で、
//! ホストは通常のデバイス生成だけを行う。

use std::sync::atomic::{AtomicU64, Ordering};

use ngpu::api::{
    Adapter, BackendType, Device, Instance, Queue, RequestAdapterOptions, RuntimeDescriptor,
};

/// ホスト所有の共有GPU。`Device`/`Queue` は Clone で同一ランタイムを
/// 共有するため、`Arc` で包まずそのまま保持・複製する。
pub struct SharedGpu {
    pub instance: Instance,
    pub adapter: Adapter,
    pub device: Device,
    pub queue: Queue,
    /// `AcceleratorHandleV2::host_table_id` に載せるID（0は無効値のため
    /// 1から採番）。import/export テーブル本体は後続スライスで
    /// このIDに紐付ける。
    host_table_id: u64,
}

impl SharedGpu {
    #[must_use]
    pub fn backend_kind(&self) -> zexium_shared_abi::AcceleratorBackend {
        match self.adapter.get_info().backend {
            BackendType::Vulkan => zexium_shared_abi::AcceleratorBackend::Vulkan,
            BackendType::Metal => zexium_shared_abi::AcceleratorBackend::Metal,
            BackendType::Dx12 => zexium_shared_abi::AcceleratorBackend::Dx12,
        }
    }

    #[must_use]
    pub fn host_table_id(&self) -> u64 {
        self.host_table_id
    }

    #[must_use]
    pub fn create_accelerator_handle(&self) -> zexium_shared_abi::AcceleratorHandleV2 {
        zexium_shared_abi::AcceleratorHandleV2::new(self.backend_kind(), self.host_table_id)
    }

    pub fn broadcast_accelerator(&self) {
        broadcast_accelerator_v2(&self.create_accelerator_handle());
    }
}

/// プラグインへ `AcceleratorHandleV2` を通知する。
/// 登録先は foundation の broadcast レジストリに一本化した
/// （合成ルートが effects/objects の受付を登録する）。
pub fn broadcast_accelerator_v2(handle: &zexium_shared_abi::AcceleratorHandleV2) {
    zexium_foundation::accelerator::broadcast(handle);
}

fn next_host_table_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// ngpuデバイスを生成し、device-lost監視を付け、V2ハンドルを
/// broadcast して返す。
///
/// media 側への共有デバイス登録は段6で
/// `zexium_media_runtime::set_shared_ngpu_device`（rendererの
/// 合成ルートが呼ぶ）に移った。ここでは行わない。
///
/// # Errors
/// インスタンス／アダプタ／ランタイム／デバイス生成の失敗。
pub fn init_shared_gpu() -> Result<SharedGpu, Box<dyn std::error::Error>> {
    let instance = Instance::new()?;
    let adapter = instance.request_adapter(&RequestAdapterOptions::default())?;
    let info = adapter.get_info();
    eprintln!(
        "[gpu_shared] ngpuアダプタ name={} vendor={} backend={:?}",
        info.name, info.vendor, info.backend
    );
    let runtime = adapter.request_runtime(&RuntimeDescriptor {
        label: Some("zexium-shared-device".to_owned()),
        ..RuntimeDescriptor::default()
    })?;
    let (device, queue) = Device::new(runtime)?;

    crate::device_lost::install_device_lost_watcher(&device);

    let gpu = SharedGpu {
        instance,
        adapter,
        device,
        queue,
        host_table_id: next_host_table_id(),
    };
    gpu.broadcast_accelerator();
    Ok(gpu)
}
