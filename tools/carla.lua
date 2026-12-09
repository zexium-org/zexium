local sys = require("tools.sys")
local files = require("tools.files")

local VERSION = "2.5.10"
local REPOSITORY = "https://github.com/falkTX/Carla.git"
local ARCHIVE_URL = ("https://github.com/falkTX/Carla/releases/download/v%s/Carla-%s-win64.zip")
    :format(VERSION, VERSION)
local LIBRARIES = {
    "libcarla_standalone2.dll",
    "libcarla_native-plugin.dll",
    "libcarla_host-plugin.dll",
    "libcarla_utils.dll",
}
local ALIASES = { ["libcarla_native-plugin.dll"] = "CarlaNativePlugin.dll" }

local M = { sdk_dir = "vendor/carla" }

local INCLUDE_DIR = M.sdk_dir .. "/include"
local LIB_DIR = M.sdk_dir .. "/lib"
local RUNTIME_DIR = M.sdk_dir .. "/runtime"

local function require_online(cfg, what)
    if cfg.offline then error(what .. " is missing and AVIQTL_OFFLINE=1", 0) end
end

local function fetch_headers(cfg)
    if sys.exists(INCLUDE_DIR .. "/CarlaHost.h") then return end
    require_online(cfg, "Carla headers")
    local clone = ".carla_tmp"
    sys.remove(clone)
    sys.run(sys.with_env({ GIT_TERMINAL_PROMPT = "0" },
        ("git clone --depth 1 %s %s"):format(REPOSITORY, clone)))
    sys.copy_tree(clone .. "/source/includes", INCLUDE_DIR)
    local backend = clone .. "/source/backend"
    local headers = {}
    for _, relative in ipairs(files.relative(backend)) do
        if not relative:find("/") and (relative:match("%.h$") or relative:match("%.hpp$")) then
            headers[#headers + 1] = backend .. "/" .. relative
        end
    end
    sys.copy_into(headers, INCLUDE_DIR)
    sys.remove(clone)
end

local function has_runtime()
    for _, name in ipairs(LIBRARIES) do
        if not sys.exists(RUNTIME_DIR .. "/" .. name) then return false end
    end
    return true
end

local function fetch_runtime(cfg)
    if has_runtime() then return end
    require_online(cfg, "Carla runtime")
    local temp = M.sdk_dir .. "/_extract_tmp"
    sys.remove(temp)
    sys.mkdir(temp)
    sys.run(("curl -fL --retry 3 --connect-timeout 30 -o %s %s")
        :format(sys.quote(temp .. "/carla.zip"), sys.quote(ARCHIVE_URL)))
    sys.run(("cmake -E chdir %s cmake -E tar xf carla.zip"):format(sys.quote(temp)))
    sys.remove(RUNTIME_DIR)
    sys.copy_tree(("%s/Carla-%s-win64/Carla"):format(temp, VERSION), RUNTIME_DIR)
    sys.remove(temp)
    if not has_runtime() then error("incomplete Carla runtime: " .. RUNTIME_DIR, 0) end

    local libraries = {}
    for i, name in ipairs(LIBRARIES) do libraries[i] = RUNTIME_DIR .. "/" .. name end
    sys.copy_into(libraries, LIB_DIR)
end

function M.setup(cfg)
    fetch_headers(cfg)
    fetch_runtime(cfg)
end

local function is_link_dll(name)
    local lower = name:lower()
    return lower:match("%.dll$") ~= nil
        and (lower:match("^carla") or lower:match("^libcarla")) ~= nil
end

function M.bundle(output_dir)
    sys.copy_tree(RUNTIME_DIR, output_dir .. "/Carla")
    for _, relative in ipairs(files.relative(LIB_DIR)) do
        if is_link_dll(relative) then
            sys.copy(LIB_DIR .. "/" .. relative, output_dir .. "/" .. relative)
            if ALIASES[relative] then
                sys.copy(LIB_DIR .. "/" .. relative, output_dir .. "/" .. ALIASES[relative])
            end
        end
    end
end

return M
