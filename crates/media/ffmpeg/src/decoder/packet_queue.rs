use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use cxx::UniquePtr;

use crate::bridge::ffi::{self, PacketCore};

use super::open::SharedDecoderCore;

pub(crate) struct PacketSlot {
    pub(crate) packet: Option<UniquePtr<PacketCore>>,
    pub(crate) eof: bool,
}

// SAFETY: PacketCore は移動のみで同時アクセスしない。
unsafe impl Send for PacketSlot {}

/// 容量1のリングバッファ。単一生産者(packet_reader_loop)・単一消費者
/// (decode_task)が前提。`sync_channel(1)`が停止/満杯待ちを提供するため、
/// 独自のCondvarポーリングは持たない。
pub(crate) struct PacketQueue {
    sender: Mutex<mpsc::SyncSender<PacketSlot>>,
    receiver: Mutex<mpsc::Receiver<PacketSlot>>,
}

impl PacketQueue {
    pub(crate) fn new() -> Self {
        let (sender, receiver) = mpsc::sync_channel(1);
        Self {
            sender: Mutex::new(sender),
            receiver: Mutex::new(receiver),
        }
    }

    pub(crate) fn push_blocking(&self, item: PacketSlot, stop: &AtomicBool) -> bool {
        if stop.load(Ordering::Acquire) {
            return false;
        }
        let sender = self.sender.lock().expect("packet queue sender poisoned");
        sender.send(item).is_ok()
    }

    pub(crate) fn pop_blocking(&self, stop: &AtomicBool) -> Option<PacketSlot> {
        if stop.load(Ordering::Acquire) {
            return None;
        }
        let receiver = self
            .receiver
            .lock()
            .expect("packet queue receiver poisoned");
        receiver.recv().ok()
    }

    pub(crate) fn flush(&self) {
        let receiver = self
            .receiver
            .lock()
            .expect("packet queue receiver poisoned");
        while receiver.try_recv().is_ok() {}
    }
}

pub(crate) struct SeekLock(pub(crate) Mutex<()>);

impl SeekLock {
    pub(crate) fn new() -> Self {
        Self(Mutex::new(()))
    }
}

pub(crate) fn packet_reader_loop(
    core: SharedDecoderCore,
    queue: Arc<PacketQueue>,
    seek_lock: Arc<SeekLock>,
    stop: Arc<AtomicBool>,
) {
    loop {
        if stop.load(Ordering::Acquire) {
            return;
        }
        let packet = {
            let _guard = seek_lock.0.lock().expect("seek lock poisoned");
            let mut core = core.lock().expect("decoder core mutex poisoned");
            ffi::decoder_read_packet(core.pin_mut())
        };
        // kind: 0=映像パケット 1=EOF 2=他ストリーム（破棄済み）。
        match ffi::packet_kind(&packet) {
            0 => {
                let pushed = queue.push_blocking(
                    PacketSlot {
                        packet: Some(packet),
                        eof: false,
                    },
                    &stop,
                );
                if !pushed {
                    return;
                }
            }
            2 => continue,
            _ => {
                let pushed = queue.push_blocking(
                    PacketSlot {
                        packet: None,
                        eof: true,
                    },
                    &stop,
                );
                if !pushed {
                    return;
                }
            }
        }
    }
}
