#pragma once
#include <variant>
#include <zexium/clients/encoder_client.hpp>

namespace zexium::Features::ExportVideo {

/// 書き出しダイアログの「書き出し」が押された。実行中なら無視する。
struct ExportTapped {
    Clients::ExportRequest request;
    friend auto operator==(const ExportTapped &, const ExportTapped &) -> bool = default;
};
struct CancelTapped {
    friend auto operator==(const CancelTapped &, const CancelTapped &) -> bool = default;
};
struct ProgressReported {
    Clients::ExportProgress progress;
    friend auto operator==(const ProgressReported &, const ProgressReported &) -> bool = default;
};
struct ExportSucceeded {
    friend auto operator==(const ExportSucceeded &, const ExportSucceeded &) -> bool = default;
};
struct ExportFailed {
    Clients::ExportError error;
    friend auto operator==(const ExportFailed &, const ExportFailed &) -> bool = default;
};

using Action = std::variant<ExportTapped, CancelTapped, ProgressReported, ExportSucceeded, ExportFailed>;

} // namespace zexium::Features::ExportVideo
