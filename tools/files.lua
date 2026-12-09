local sys = require("tools.sys")

local M = {}

function M.name(path)
    return path:match("[^/]+$")
end

local function listed_prefix(dir)
    local base = sys.slash(dir)
    if sys.windows and not base:match("^%a:") then base = sys.cwd() .. "/" .. base end
    return (base:gsub("/*$", "/"))
end

function M.relative(dir)
    local prefix = listed_prefix(dir)
    local result = {}
    for _, path in ipairs(sys.list((dir:gsub("/+$", "")))) do
        if path:sub(1, #prefix):lower() == prefix:lower() then
            result[#result + 1] = path:sub(#prefix + 1)
        end
    end
    return result
end

function M.copy_filtered(source, destination, accept)
    local groups = {}
    for _, relative in ipairs(M.relative(source)) do
        if accept(relative) then
            local parent = relative:match("^(.*)/") or ""
            local target = parent == "" and destination or destination .. "/" .. parent
            groups[target] = groups[target] or {}
            table.insert(groups[target], source .. "/" .. relative)
        end
    end
    for target, paths in pairs(groups) do sys.copy_into(paths, target) end
end

return M
