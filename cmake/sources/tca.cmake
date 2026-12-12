# 明示ソースリスト（GLOB 禁止）。追加・削除はこのファイルで行う。整合は zexium_verify_sources が検査する。
# tca は Qt 非依存。テスト用ヘッダ（TestStore 等）は ZEXIUM_TCA_TESTING_HEADERS に分け、本番ターゲットへ含めない。

set(ZEXIUM_TCA_SOURCES
    modules/tca/src/dependencies.cpp
)

set(ZEXIUM_TCA_HEADERS
    modules/tca/include/zexium/tca/action_path.hpp
    modules/tca/include/zexium/tca/cancel_key.hpp
    modules/tca/include/zexium/tca/concepts.hpp
    modules/tca/include/zexium/tca/dependencies.hpp
    modules/tca/include/zexium/tca/effect.hpp
    modules/tca/include/zexium/tca/effect_runner.hpp
    modules/tca/include/zexium/tca/executor.hpp
    modules/tca/include/zexium/tca/observation.hpp
    modules/tca/include/zexium/tca/overloaded.hpp
    modules/tca/include/zexium/tca/reducer.hpp
    modules/tca/include/zexium/tca/reducers.hpp
    modules/tca/include/zexium/tca/runner_core.hpp
    modules/tca/include/zexium/tca/runner_support.hpp
    modules/tca/include/zexium/tca/scoped_store.hpp
    modules/tca/include/zexium/tca/send.hpp
    modules/tca/include/zexium/tca/store.hpp
)

# zexium_TcaTesting（ZexiumTest.cmake、ZEXIUM_BUILD_TESTS=ON 時のみ）が公開する。
set(ZEXIUM_TCA_TESTING_HEADERS
    modules/tca/testing/include/zexium/tca/testing/test_scheduler.hpp
    modules/tca/testing/include/zexium/tca/testing/test_store.hpp
)
