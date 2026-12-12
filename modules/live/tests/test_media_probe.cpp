#define DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN
#include <array>
#include <cstdint>
#include <doctest/doctest.h>
#include <filesystem>
#include <fstream>
#include <string>
#include <zexium/live/media/media_probe.hpp>

namespace {

void put16(std::ofstream &out, std::uint16_t value) { out.write(reinterpret_cast<const char *>(&value), sizeof(value)); }
void put32(std::ofstream &out, std::uint32_t value) { out.write(reinterpret_cast<const char *>(&value), sizeof(value)); }

/// 8 kHz、モノラル、16 bit、1 秒の無音 WAV を書き出す。
[[nodiscard]] auto writeSilentWav(const std::filesystem::path &path) -> bool {
    constexpr std::uint32_t sampleRate = 8000;
    constexpr std::uint32_t dataBytes = sampleRate * 2;
    std::ofstream out(path, std::ios::binary);
    out.write("RIFF", 4);
    put32(out, 36 + dataBytes);
    out.write("WAVEfmt ", 8);
    put32(out, 16);
    put16(out, 1);
    put16(out, 1);
    put32(out, sampleRate);
    put32(out, sampleRate * 2);
    put16(out, 2);
    put16(out, 16);
    out.write("data", 4);
    put32(out, dataBytes);
    const std::string silence(dataBytes, '\0');
    out.write(silence.data(), static_cast<std::streamsize>(silence.size()));
    return out.good();
}

} // namespace

TEST_CASE("probe reads the audio stream of a WAV file") {
    const auto path = std::filesystem::temp_directory_path() / "zexium_probe_test.wav";
    REQUIRE(writeSilentWav(path));
    const auto result = zexium::LiveMedia::makeMediaClient().probe(path.string());
    std::filesystem::remove(path);
    REQUIRE(result.has_value());
    CHECK(result->hasAudio);
    CHECK_FALSE(result->hasVideo);
    CHECK(result->sampleRate == 8000);
    CHECK(result->channels == 1);
    CHECK(result->durationSeconds == doctest::Approx(1.0).epsilon(0.01));
}

TEST_CASE("probe reports a missing file") {
    const auto result = zexium::LiveMedia::makeMediaClient().probe("/nonexistent/zexium/missing.mp4");
    REQUIRE_FALSE(result.has_value());
    CHECK(result.error().kind == zexium::Clients::MediaError::Kind::notFound);
}
