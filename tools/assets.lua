local sys = require("tools.sys")
local files = require("tools.files")

local ASSET_DIRS = { "effects", "objects", "common/shaders" }
local SHADER_SOURCES = { frag = true, vert = true, comp = true, glsl = true }

local function is_runtime_asset(path)
    return not SHADER_SOURCES[path:match("%.([^./]+)$") or ""]
end

local function is_top_level_qsb(path)
    return not path:find("/") and path:match("%.qsb$") ~= nil
end

local function is_translation(path)
    return path:match("%.qm$") ~= nil and not path:find("CMakeFiles/", 1, true)
end

return function(cfg, destination)
    for _, dir in ipairs(ASSET_DIRS) do
        files.copy_filtered("ui/qml/" .. dir, destination .. "/" .. dir, is_runtime_asset)
        files.copy_filtered(cfg.work_dir .. "/" .. dir, destination .. "/" .. dir, is_top_level_qsb)
    end
    files.copy_filtered("plugins", cfg.output_dir .. "/plugins", function() return true end)

    local translations = {}
    for _, relative in ipairs(files.relative(cfg.work_dir)) do
        if is_translation(relative) then
            translations[#translations + 1] = cfg.work_dir .. "/" .. relative
        end
    end
    sys.copy_into(translations, destination .. "/i18n")
end
