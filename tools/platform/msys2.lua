local sys = require("tools.sys")
local assets = require("tools.assets")
local carla = require("tools.carla")
local dlls = require("tools.platform.windows_dlls")

local PACKAGES = { "git", "zip" }
for _, name in ipairs({
    "toolchain", "cmake", "ninja", "qt6", "ffmpeg", "luajit", "just",
    "vulkan-loader", "vulkan-headers", "pkg-config", "mold", "lilv", "ladspa-sdk",
    "curl", "extra-cmake-modules", "clang-tools-extra", "cppcheck",
}) do
    PACKAGES[#PACKAGES + 1] = "mingw-w64-ucrt-x86_64-" .. name
end

local M = { archive_name = "AviQtl-MSYS2-UCRT64-x86_64", executable = "AviQtl.exe" }

function M.install(cfg)
    if os.getenv("MSYSTEM") ~= "UCRT64" then error("run inside MSYS2 UCRT64", 0) end
    if not cfg.offline then
        sys.run("pacman -Syu --needed --noconfirm " .. table.concat(PACKAGES, " "))
    end
    carla.setup(cfg)
end

local function deploy_qt(cfg, executable)
    local tool = sys.which("windeployqt6") and "windeployqt6" or "windeployqt"
    local located = sys.which(tool) or error("windeployqt not found", 0)
    local bin = located:match("^(.*)[\\/]")
    local share_bin = bin:match("^(.*)[\\/]") .. "\\share\\qt6\\bin"
    local command = sys.join({
        tool, "--qmldir", "ui/qml", "--no-translations",
        cfg.debug and "--debug" or "--release", executable, "--dir", cfg.output_dir,
    })
    sys.run(sys.with_env({ PATH = bin .. ";" .. share_bin .. ";%PATH%" }, command))
end

function M.package(cfg)
    local executable = cfg.output_dir .. "/" .. M.executable
    sys.copy(cfg.work_dir .. "/bin/" .. M.executable, executable)
    assets(cfg, cfg.output_dir)
    carla.bundle(cfg.output_dir)
    dlls.bundle_runtime(cfg.output_dir)
    deploy_qt(cfg, executable)
    dlls.bundle_dependencies(cfg.output_dir)
    sys.write(cfg.output_dir .. "/qt.conf", "[Paths]\nPlugins = .\n")
end

function M.archive(cfg, zip_path)
    sys.run(("cmake -E chdir %s zip -qr %s ."):format(sys.quote(cfg.output_dir), sys.quote(zip_path)))
end

return M
