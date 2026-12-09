local sys = require("tools.sys")
local sources = require("tools.sources")

local FORMATTERS = {
    { candidates = { "clang-format" },                                          extensions = { "cpp", "hpp" } },
    { candidates = { "qmlformat", "qmlformat6", "/usr/lib/qt6/bin/qmlformat" }, extensions = { "qml" } },
}

local function report(message)
    io.stdout:write(message, "\n")
    io.stdout:flush()
end

local function format_each(tool, paths)
    for index, path in ipairs(paths) do
        report(("[%d/%d] %s %s"):format(index, #paths, tool, path))
        sys.run(tool .. " -i " .. sys.quote(path))
    end
end

return function()
    for _, formatter in ipairs(FORMATTERS) do
        report("locating: " .. formatter.candidates[1])
        local tool = sys.find_tool(formatter.candidates)
            or error(formatter.candidates[1] .. " not found", 0)
        report("listing: " .. table.concat(formatter.extensions, ", "))
        format_each(tool, sources(formatter.extensions))
    end
end
