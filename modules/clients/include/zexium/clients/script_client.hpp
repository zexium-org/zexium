#pragma once
#include <functional>
#include <string>
#include <zexium/clients/unimplemented.hpp>

namespace zexium::Clients {

/// スクリプト Client。式評価は任意のスレッドから呼べる。start と update はメインスレッド専用（Scheduler::post 経由）。
struct ScriptClient {
    /// 式 expression を評価する。評価に失敗した場合は currentValue を返す。
    using Evaluate = std::function<double(const std::string &expression, double time, int index, double currentValue)>;
    /// Mod の読み込みと初期化。
    using Start = std::function<void()>;
    /// Mod のフック呼び出し 1 回分。
    using Update = std::function<void()>;

    Evaluate evaluate;
    Start start;
    Update update;

    [[nodiscard]] static auto testValue() -> ScriptClient {
        return ScriptClient{.evaluate = unimplemented<Evaluate>("ScriptClient.evaluate"), .start = unimplemented<Start>("ScriptClient.start"), .update = unimplemented<Update>("ScriptClient.update")};
    }
};

} // namespace zexium::Clients
