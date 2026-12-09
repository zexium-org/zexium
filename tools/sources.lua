local sys = require("tools.sys")

local EXCLUDED = { vendor = true, clap = true, vst3sdk = true, build = true, dist = true }

local function is_owned(path)
    for part in path:gmatch("([^/]+)/") do
        if EXCLUDED[part] then return false end
    end
    local name = path:match("[^/]+$")
    return not (name:match("^moc_") or name:match("^qrc_"))
end

return function(extensions)
    local result = {}
    for _, path in ipairs(sys.files(extensions)) do
        if is_owned(path) then result[#result + 1] = path end
    end
    return result
end
