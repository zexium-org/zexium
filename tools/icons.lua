local sys = require("tools.sys")

local CSS_PATH = "ui/resources/remixicon.css"
local OUT_PATH = "ui/qml/common/Icons.js"
local PATTERN = '%.ri%-([%w_%-]+):before%s*{%s*content:%s*"\\(%w+)"'

return function()
    local css = io.open(CSS_PATH, "rb") or error(CSS_PATH .. " not found", 0)
    local content = css:read("*a")
    css:close()

    local lines = { ".pragma library", "", "const RI = {" }
    local count = 0
    for name, code in content:gmatch(PATTERN) do
        local key = name:gsub("-", "_")
        lines[#lines + 1] = ('    "%s": "\\u%s",'):format(key, code)
        count = count + 1
    end
    lines[#lines + 1] = "};"
    lines[#lines + 1] = ""

    sys.write(OUT_PATH, table.concat(lines, "\n"))
    print(("%d icons -> %s"):format(count, OUT_PATH))
end
