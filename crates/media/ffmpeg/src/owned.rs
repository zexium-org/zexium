//! C++ 側の復号器と符号化器の単独所有。

use std::pin::Pin;
use std::ptr::NonNull;

use cxx::UniquePtr;
use cxx::memory::UniquePtrTarget;

use crate::bridge::ffi;

/// 生成したスレッドと別のスレッドで使い、破棄できる C++ の型。
///
/// # Safety
/// 実装する型は、スレッド固有の状態を持たないこと。
pub unsafe trait ThreadMovable: UniquePtrTarget {}

// SAFETY: `cpp/decoder.cc` の復号器はスレッド固有の状態を持たない。
unsafe impl ThreadMovable for ffi::VideoDecoder {}
// SAFETY: `cpp/encoder.cc` の符号化器はスレッド固有の状態を持たない。
unsafe impl ThreadMovable for ffi::VideoEncoder {}

/// `UniquePtr` から受け取った所有権を持つ。指す先は破棄まで生き、移動しない。
pub struct Owned<T: ThreadMovable>(NonNull<T>);

// SAFETY: 単独所有なので別名はない。`T: ThreadMovable` により別スレッドで使える。
unsafe impl<T: ThreadMovable> Send for Owned<T> {}

impl<T: ThreadMovable> Owned<T> {
    pub fn new(owned: UniquePtr<T>) -> Result<Self, String> {
        NonNull::new(owned.into_raw())
            .map(Self)
            .ok_or_else(|| "FFmpeg の生成結果が空".to_owned())
    }

    pub const fn get(&self) -> &T {
        // SAFETY: `new` で非ヌルを確認し、`drop` まで解放しない。
        unsafe { self.0.as_ref() }
    }

    pub const fn pin_mut(&mut self) -> Pin<&mut T> {
        // SAFETY: `&mut self` が排他性を保証する。C++ の実体はヒープ上で移動しない。
        unsafe { Pin::new_unchecked(self.0.as_mut()) }
    }
}

impl<T: ThreadMovable> Drop for Owned<T> {
    fn drop(&mut self) {
        // SAFETY: `into_raw` で得たポインタを一度だけ `UniquePtr` へ戻して解放する。
        drop(unsafe { UniquePtr::from_raw(self.0.as_ptr()) });
    }
}
