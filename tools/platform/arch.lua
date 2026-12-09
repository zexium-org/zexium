local sys = require("tools.sys")
local assets = require("tools.assets")

local PACKAGES = {
    "base-devel", "git", "cmake", "ninja", "clang", "mold", "zip",
    "mesa", "vulkan-devel", "spirv-tools", "libxkbcommon", "wayland", "wayland-protocols",
    "libffi", "ffmpeg", "luajit", "fftw",
    "qt6-base", "qt6-wayland", "qt6-declarative", "qt6-quick3d", "qt6-multimedia",
    "qt6-shadertools", "qt6-svg", "qt6-5compat", "qt6-tools",
    "lilv", "ladspa", "carla",
    "openmp", "extra-cmake-modules", "fluidsynth",
    "cppcheck", "clazy",
}

local M = { archive_name = "AviQtl-Arch-Linux-x86_64", executable = "AviQtl" }

function M.install(cfg)
    if cfg.offline then return end
    if not sys.which("pacman") then error("pacman not found: Arch Linux is required", 0) end
    sys.run("sudo pacman -Syu --needed --noconfirm " .. table.concat(PACKAGES, " "))
end

function M.package(cfg)
    sys.copy(cfg.work_dir .. "/bin/AviQtl", cfg.output_dir .. "/AviQtl")
    assets(cfg, cfg.output_dir)
end

function M.archive(cfg, zip_path)
    sys.run(("cmake -E chdir %s zip -qr %s ."):format(sys.quote(cfg.output_dir), sys.quote(zip_path)))
end

return M
