#pragma once

namespace zexium::Tca {

/// std::visit 用の関数オブジェクト合成。Reducer が Action（std::variant）を選択肢ごとに処理する際に使う。
template <class... Ts> struct Overloaded : Ts... {
    using Ts::operator()...;
};
template <class... Ts> Overloaded(Ts...) -> Overloaded<Ts...>;

} // namespace zexium::Tca
