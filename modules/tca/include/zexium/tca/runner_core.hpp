#pragma once
#include <atomic>
#include <cstddef>
#include <functional>
#include <memory>
#include <unordered_map>
#include <utility>
#include <variant>
#include <vector>
#include <zexium/tca/effect.hpp>
#include <zexium/tca/runner_support.hpp>

namespace zexium::Tca::detail {

/// Effect の実行系。状態は全てメインスレッド専用。補助スレッドが触れるのは m_executor（構築後不変）と CancelToken::cancelled のみ。
/// 非同期タスクは shared_ptr<RunnerCore> を保持する。Runner の破棄後もタスクは安全に完了し、close() 済みのため配送しない。
template <ActionLike A> class RunnerCore : public std::enable_shared_from_this<RunnerCore<A>> {
    using Steps = std::vector<std::shared_ptr<Effect<A>>>;

  public:
    RunnerCore(Executor executor, std::function<void(A)> deliver) : m_executor(std::move(executor)), m_deliver(std::move(deliver)) {}

    /// 以降の開始と配送を止め、実行中の全処理を取り消す。
    void close() {
        m_closed = true;
        for (auto &[key, tokens] : m_tokens)
            for (auto &token : tokens)
                token->cancelled.store(true);
        m_tokens.clear();
    }

    [[nodiscard]] auto inFlight() const noexcept -> std::size_t { return m_inFlight; }

    void start(Effect<A> effect, std::function<void()> onComplete) {
        if (m_closed)
            return;
        auto operations = std::move(effect).release();
        if (operations.empty()) {
            if (onComplete)
                onComplete();
            return;
        }
        const auto join = std::make_shared<Join>(operations.size(), std::move(onComplete));
        for (auto &operation : operations)
            std::visit([&](auto &op) { begin(std::move(op), join); }, operation);
    }

  private:
    void begin(typename Effect<A>::Run run, const std::shared_ptr<Join> &join) {
        const auto token = enter(run.bindings);
        ++m_inFlight;
        const auto self = this->shared_from_this();
        Send<A> send{[self, token](A action) { self->m_executor.post([self, token, action = std::move(action)]() mutable { self->deliver(*token, std::move(action)); }); }, [token] { return token->cancelled.load(); }};
        m_executor.spawn([self, token, join, send = std::move(send), work = std::move(run.work)]() mutable {
            if (!token->cancelled.load())
                work(send);
            self->m_executor.post([self, token, join] { self->complete(token, join); });
        });
    }

    void begin(typename Effect<A>::Delay delay, const std::shared_ptr<Join> &join) {
        const auto token = enter(delay.bindings);
        ++m_inFlight;
        m_executor.postAfter(delay.duration, [self = this->shared_from_this(), token, join, action = std::move(delay.action)]() mutable {
            self->deliver(*token, std::move(action));
            self->complete(token, join);
        });
    }

    void begin(typename Effect<A>::Cancel cancel, const std::shared_ptr<Join> &join) {
        if (const auto entry = m_tokens.find(cancel.key); entry != m_tokens.end()) {
            for (auto &token : entry->second)
                token->cancelled.store(true);
            m_tokens.erase(entry);
        }
        join->arrive();
    }

    void begin(typename Effect<A>::Sequence sequence, const std::shared_ptr<Join> &join) {
        const auto token = enter(sequence.bindings);
        step(std::make_shared<Steps>(std::move(sequence.steps)), 0, token, join);
    }

    void step(const std::shared_ptr<Steps> &steps, std::size_t index, const std::shared_ptr<CancelToken> &token, const std::shared_ptr<Join> &join) {
        if (index == steps->size() || token->cancelled.load()) {
            leave(token);
            join->arrive();
            return;
        }
        start(std::move(*(*steps)[index]), [self = this->shared_from_this(), steps, index, token, join] { self->step(steps, index + 1, token, join); });
    }

    /// token を作り bindings の各 ID へ登録する。cancelInFlight の ID では、既存の実行中処理を先に取り消す。
    auto enter(const std::vector<CancelBinding> &bindings) -> std::shared_ptr<CancelToken> {
        auto token = std::make_shared<CancelToken>();
        for (const auto &binding : bindings) {
            auto &tokens = m_tokens[binding.key];
            if (binding.cancelInFlight)
                std::erase_if(tokens, [&](const auto &other) {
                    if (other == token)
                        return false;
                    other->cancelled.store(true);
                    return true;
                });
            tokens.push_back(token);
            token->keys.push_back(binding.key);
        }
        return token;
    }

    void leave(const std::shared_ptr<CancelToken> &token) {
        for (const auto &key : token->keys) {
            const auto entry = m_tokens.find(key);
            if (entry == m_tokens.end())
                continue;
            std::erase(entry->second, token);
            if (entry->second.empty())
                m_tokens.erase(entry);
        }
    }

    void complete(const std::shared_ptr<CancelToken> &token, const std::shared_ptr<Join> &join) {
        leave(token);
        --m_inFlight;
        join->arrive();
    }

    void deliver(const CancelToken &token, A action) {
        if (m_closed || token.cancelled.load())
            return;
        m_deliver(std::move(action));
    }

    Executor m_executor;
    std::function<void(A)> m_deliver;
    std::unordered_map<CancelKey, std::vector<std::shared_ptr<CancelToken>>> m_tokens;
    std::size_t m_inFlight = 0;
    bool m_closed = false;
};

} // namespace zexium::Tca::detail
