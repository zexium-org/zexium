#pragma once
#include <QVideoFrame>
#include <array>
#include <memory>
#include <optional>
#include <rhi/qrhi.h>
#include <span>
#include <unordered_map>
#include <zexium/ui/composite_snapshot.hpp>

namespace zexium::Core {
class VideoFrameStore;
}

namespace zexium::UI {

/// レンダースレッド専用。動画・画像・テキストを RGBA16F（リニア・乗算済みアルファ）テクスチャへ正規化して保持する。
/// 入力はプレーン単位で GPU へ転送し、Compute Shader（input_to_linear.comp）で変換する。
class InputTextureCache {
  public:
    explicit InputTextureCache(QRhi *rhi);
    ~InputTextureCache();

    InputTextureCache(const InputTextureCache &) = delete;
    auto operator=(const InputTextureCache &) -> InputTextureCache & = delete;
    InputTextureCache(InputTextureCache &&) = delete;
    auto operator=(InputTextureCache &&) -> InputTextureCache & = delete;

    [[nodiscard]] auto isAvailable() const -> bool { return m_pipeline != nullptr; }

    /// 更新が必要なクリップの入力を転送・変換する。描画パスの外側（beginPass 前）で呼ぶ。
    void update(QRhiCommandBuffer *cb, std::span<const ClipSnapshot> clips, const Core::VideoFrameStore *store);

    /// 変換済みテクスチャ。未準備のクリップは nullptr。
    [[nodiscard]] auto linearTexture(int clipId) const -> QRhiTexture *;

    /// 変換済みテクスチャのピクセルサイズ。未準備のクリップは空。
    [[nodiscard]] auto textureSize(int clipId) const -> QSize;

    /// 出力テクスチャの再作成・破棄ごとに増加する。これを束縛した参照側はキャッシュを無効化する。
    [[nodiscard]] auto epoch() const -> quint64 { return m_epoch; }

  private:
    enum class Format : int { Rgba8 = 0, Rgba16 = 1, Nv12 = 2, Yuv420p = 3, P010 = 4 };

    struct PlaneData {
        QByteArray bytes;
        int stride = 0;
        QSize size;
        QRhiTexture::Format format = QRhiTexture::RGBA8;
    };

    struct Payload {
        Format format = Format::Rgba8;
        QSize size;
        bool premultiplied = false;
        std::array<PlaneData, 3> planes{};
        int planeCount = 0;
    };

    struct Entry {
        bool valid = false;
        quint64 generation = 0;
        TextStyle text;
        Format format = Format::Rgba8;
        QSize size;
        std::array<std::unique_ptr<QRhiTexture>, 3> planes;
        std::unique_ptr<QRhiTexture> output;
        std::unique_ptr<QRhiBuffer> params;
        std::unique_ptr<QRhiShaderResourceBindings> srb;
    };

    [[nodiscard]] static auto payloadFromImage(const QImage &image, bool premultiplied) -> std::optional<Payload>;
    [[nodiscard]] static auto payloadFromFrame(QVideoFrame frame) -> std::optional<Payload>;
    [[nodiscard]] static auto loadPayload(const ClipSnapshot &clip, const Entry &entry, const Core::VideoFrameStore *store, quint64 &generation) -> std::optional<Payload>;
    [[nodiscard]] auto ensureResources(Entry &entry, const Payload &payload) -> bool;
    void upload(Entry &entry, const Payload &payload, QRhiResourceUpdateBatch &batch) const;
    [[nodiscard]] auto buildBindings(QRhiTexture *output, const std::array<QRhiTexture *, 3> &planes, QRhiBuffer *params) const -> std::unique_ptr<QRhiShaderResourceBindings>;

    QRhi *m_rhi;
    std::unique_ptr<QRhiSampler> m_sampler;
    std::unique_ptr<QRhiTexture> m_dummy;
    std::unique_ptr<QRhiTexture> m_dummyOutput;
    std::unique_ptr<QRhiBuffer> m_dummyParams;
    std::unique_ptr<QRhiShaderResourceBindings> m_layoutSrb;
    std::unique_ptr<QRhiComputePipeline> m_pipeline;
    bool m_dummyUploaded = false;
    quint64 m_epoch = 0;
    std::unordered_map<int, Entry> m_entries;
};

} // namespace zexium::UI
