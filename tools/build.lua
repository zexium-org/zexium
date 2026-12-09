local sys = require("tools.sys")
local icons = require("tools.icons")

local ARTIFACTS = { ".build_tmp", ".carla_tmp", "build", "dist", "check_result.xml" }

local M = {}

local function platform(cfg)
    return require("tools.platform." .. cfg.target)
end

local function configure(cfg)
    local args = {
        "cmake", "--preset", cfg.preset,
        "-DZEXIUM_VERSION_MAJOR=" .. cfg.version_major,
        "-DZEXIUM_VERSION_MINOR=" .. cfg.version_minor,
        "-DZEXIUM_VERSION_PATCH=" .. cfg.version_patch,
        "-DZEXIUM_VERSION_STRING=" .. cfg.version,
        "-DZEXIUM_VERSION_CODENAME=" .. cfg.codename,
    }
    sys.run(sys.join(args))
end

function M.prepare(cfg)
    platform(cfg).install(cfg)
    icons()
end

function M.build(cfg)
    local target = platform(cfg)
    icons()
    configure(cfg)
    local cmake_build = "cmake --build --preset " .. cfg.preset
    sys.run(cmake_build .. " --target zexium_lupdate")
    sys.run(cmake_build .. " -j " .. sys.cpu_count())

    sys.remove(cfg.output_dir)
    sys.mkdir(cfg.output_dir)
    target.package(cfg)

    sys.mkdir(cfg.dist_dir)
    local suffix = cfg.mode == "release" and "" or "-" .. cfg.mode
    local zip_path = cfg.root .. "/" .. cfg.dist_dir .. "/" .. target.archive_name .. suffix .. ".zip"
    sys.remove(zip_path)
    target.archive(cfg, zip_path)
    print("archive: " .. zip_path)
end

function M.run(cfg, args)
    local executable = cfg.root .. "/" .. cfg.output_dir .. "/" .. platform(cfg).executable
    if not sys.exists(executable) then error("not built: run `just build` first", 0) end
    sys.run(sys.quote(executable) .. " " .. sys.join(args))
end

function M.clean()
    for _, path in ipairs(ARTIFACTS) do sys.remove(path) end
end

return M
