local sys = require("tools.sys")

local TARGETS = { Windows = "msys2", OSX = "xcode", Linux = "arch" }
local MODES = { debug = true, release = true, asan = true }

local M = {}

function M.load(options)
    local target = TARGETS[jit.os] or error("unsupported OS: " .. jit.os, 0)
    local mode = (options.mode or "release"):lower()
    if not MODES[mode] then error("mode must be Debug, Release or Asan", 0) end
    if mode == "asan" and target == "msys2" then error("Asan is unsupported on MinGW", 0) end
    local preset = target .. "-" .. mode
    local version = options.version or "0.0.0"
    local major, minor, patch = version:match("^(%d+)%.(%d+)%.(%d+)")
    return {
        target = target,
        mode = mode,
        preset = preset,
        debug = mode ~= "release",
        version = version,
        version_major = tonumber(major) or 0,
        version_minor = tonumber(minor) or 0,
        version_patch = tonumber(patch) or 0,
        codename = options.codename or "Unstable",
        offline = os.getenv("zexium_OFFLINE") == "1",
        root = sys.cwd(),
        work_dir = ".build_tmp/" .. preset,
        output_dir = "build",
        dist_dir = "dist",
    }
end

return M
