#pragma once
#include <QString>
#include <zexium/clients/package_client.hpp>

namespace zexium::LiveQt {

/// Qt Network と Qt Core による PackageClient。全操作はブロックし、呼び出しスレッド上で完結する（補助スレッド専用）。
/// directory は索引キャッシュ（<SHA1(url)>.json、feed_<SHA1(feedUrl)>.xml）と installed.json の保存先。無ければ作成する。
/// install は導入済みとして記録するのみで、ファイルのダウンロードは行わない（旧 PackageManager と同じ）。
[[nodiscard]] auto makePackageClient(QString directory) -> Clients::PackageClient;

} // namespace zexium::LiveQt
