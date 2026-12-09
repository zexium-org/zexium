local sys = require("tools.sys")
local assets = require("tools.assets")

local PACKAGES = {
    "cmake", "ninja", "qt6", "ffmpeg", "luajit", "just",
    "vulkan-headers", "vulkan-loader", "spirv-tools", "pkg-config",
    "lilv", "extra-cmake-modules", "carla", "clang-format", "cppcheck",
}
local BUNDLE = "AviQtl.app"
local DISCOVERY = "carla-discovery-native"

local M = {
    archive_name = "AviQtl-macOS-Xcode-Universal",
    executable = BUNDLE .. "/Contents/MacOS/AviQtl",
}

local function brew_prefix(formula)
    return sys.lines("brew --prefix " .. (formula or ""))[1]
        or error("brew --prefix failed: " .. (formula or ""), 0)
end

function M.install(cfg)
    if cfg.offline then return end
    if not sys.which("brew") then error("Homebrew not found", 0) end
    sys.run("brew install " .. table.concat(PACKAGES, " "))
end

local function bundle_discovery(app)
    for _, path in ipairs(sys.list(brew_prefix("carla"))) do
        if path:match("[^/]+$") == DISCOVERY then
            return sys.copy(path, app .. "/Contents/MacOS/" .. DISCOVERY)
        end
    end
    print("warning: " .. DISCOVERY .. " not found")
end

function M.package(cfg)
    local app = cfg.output_dir .. "/" .. BUNDLE
    sys.copy_tree(cfg.work_dir .. "/bin/" .. BUNDLE, app)
    assets(cfg, app .. "/Contents/Resources")
    sys.run(sys.join({
        brew_prefix("qt6") .. "/bin/macdeployqt", app,
        "-qmldir=ui/qml", "-verbose=1", "-no-codesign",
    }))
    sys.try("install_name_tool -delete_rpath /opt/homebrew/lib "
        .. sys.quote(cfg.output_dir .. "/" .. M.executable))
    sys.remove(app .. "/Contents/Resources/qml/AviQtl")
    sys.remove(app .. "/Contents/PlugIns/qml/AviQtl")
    bundle_discovery(app)
    sys.run("codesign --deep --force --sign - " .. sys.quote(app))
end

function M.archive(cfg, zip_path)
    sys.run(("cmake -E chdir %s zip -qry %s %s")
        :format(sys.quote(cfg.output_dir), sys.quote(zip_path), BUNDLE))
end

return M
