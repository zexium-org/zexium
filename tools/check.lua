local sys = require("tools.sys")
local sources = require("tools.sources")

local TIDY_CHECKS = "bugprone-*,performance-*,portability-*,modernize-*,clang-analyzer-*,qt-*"
local FULL_TIDY_CHECKS = TIDY_CHECKS .. ",readability-*,cppcoreguidelines-*,cert-*"
local QT_MACROS = {
    "Q_OBJECT=", "Q_INVOKABLE=", "Q_PROPERTY(...)=", "Q_SIGNALS=protected",
    "Q_SLOTS=", "Q_EMIT=", "slots=", "signals=protected:",
}
local BASE_SUPPRESSIONS = { "missingIncludeSystem", "unmatchedSuppression", "unknownMacro" }
local XML_REPORT = "check_result.xml"

local FLAGS = { full = true, fix = true, xml = true }
local VALUES = {
    ["jobs"] = true,
    ["level"] = true,
    ["suppress"] = true,
    ["build-dir"] = true,
    ["clazy-level"] = true,
    ["import-path"] = true,
}
local ORDER = { "qml", "clazy", "tidy", "cppcheck" }

local function parse(cfg, args)
    local options = {
        jobs = sys.cpu_count(),
        level = "normal",
        suppress = ".cppcheck_suppress",
        ["build-dir"] = cfg.work_dir,
        ["clazy-level"] = "1",
        imports = {},
        skip = {},
    }
    for _, argument in ipairs(args) do
        local key, value = argument:match("^%-%-([%w%-]+)=(.+)$")
        local flag = argument:match("^%-%-([%w%-]+)$")
        local skipped = flag and flag:match("^skip%-(%a+)$")
        if key == "import-path" then
            table.insert(options.imports, value)
        elseif key and VALUES[key] then
            options[key] = value
        elseif flag and FLAGS[flag] then
            options[flag] = true
        elseif skipped then
            options.skip[skipped] = true
        else
            error("unknown check option: " .. argument, 0)
        end
    end
    if options.full then
        options.level, options["clazy-level"], options.fix = "all", "2", true
    end
    return options
end

local function optional_tool(candidates)
    local tool = sys.find_tool(candidates)
    if not tool then print("skip: " .. candidates[1] .. " not found") end
    return tool
end

local function require_database(options)
    local path = options["build-dir"] .. "/compile_commands.json"
    if not sys.exists(path) then error(path .. " not found: run `just build` first", 0) end
end

local CHECKS = {}

function CHECKS.qml(options)
    local tool = optional_tool({ "qmllint", "qmllint6", "/usr/lib/qt6/bin/qmllint" })
    local paths = sources({ "qml" })
    if not tool or #paths == 0 then return true end
    local imports = { unpack(options.imports) }
    imports[#imports + 1] = options["build-dir"] .. "/qml"
    imports[#imports + 1] = options["build-dir"] .. "/zexium"
    local command = tool
    for _, path in ipairs(imports) do command = command .. " -I " .. sys.quote(path) end
    return sys.batch(command, paths, "", sys.try)
end

function CHECKS.clazy(options)
    local tool = optional_tool({ "clazy-standalone", "clazy" })
    if not tool then return true end
    require_database(options)
    local levels = tonumber(options["clazy-level"]) >= 2 and "level1,level2" or "level1"
    local command = ("%s %s %s"):format(tool,
        sys.quote("-p=" .. options["build-dir"]),
        sys.quote("-checks=" .. levels .. ",qstring-allocations"))
    return sys.batch(command, sources({ "cpp" }), "", sys.try)
end

function CHECKS.tidy(options)
    local runner = sys.find_tool({ "run-clang-tidy" })
    local tool = runner or optional_tool({ "clang-tidy" })
    if not tool then return true end
    require_database(options)
    local checks = options.full and FULL_TIDY_CHECKS or TIDY_CHECKS
    local arguments = runner
        and { "-p", options["build-dir"], "-j", tostring(options.jobs), "-checks=" .. checks, "-quiet" }
        or { "-p=" .. options["build-dir"], "--checks=" .. checks, "--quiet" }
    if options.fix then arguments[#arguments + 1] = runner and "-fix" or "--fix-errors" end
    return sys.batch(tool .. " " .. sys.join(arguments), sources({ "cpp" }), "", sys.try)
end

local function suppressions(path)
    local result = { unpack(BASE_SUPPRESSIONS) }
    local file = io.open(path, "rb")
    if not file then return result end
    for line in file:lines() do
        local rule = line:match("^%s*(.-)%s*$")
        if rule ~= "" and rule:sub(1, 1) ~= "#" then result[#result + 1] = rule end
    end
    file:close()
    return result
end

local function include_dirs()
    local seen, result = {}, {}
    for _, path in ipairs(sources({ "hpp" })) do
        local dir = path:match("^(.*/include)/zexium/") or path:match("^(.*)/") or "."
        if not seen[dir] then
            seen[dir] = true
            result[#result + 1] = dir
        end
    end
    return result
end

function CHECKS.cppcheck(options)
    local tool = optional_tool({ "cppcheck" })
    if not tool then return true end
    local command = {
        "-j" .. options.jobs, "--std=c++26",
        options.level == "all" and "--enable=all"
        or "--enable=warning,performance,portability,information,style",
    }
    local function add(argument) command[#command + 1] = argument end
    for _, dir in ipairs(include_dirs()) do add("-I" .. dir) end
    for _, macro in ipairs(QT_MACROS) do add("-D" .. macro) end
    for _, rule in ipairs(suppressions(options.suppress)) do add("--suppress=" .. rule) end

    local database = options["build-dir"] .. "/compile_commands.json"
    if sys.exists(database) then
        add("--project=" .. database)
    else
        sys.mkdir(".build_tmp")
        local list = ".build_tmp/cppcheck_files.txt"
        sys.write(list, table.concat(sources({ "cpp" }), "\n") .. "\n")
        add("--file-list=" .. list)
    end
    if options.xml then
        add("--xml")
        add("--xml-version=2")
        add("--output-file=" .. XML_REPORT)
    else
        add("--template={file}:{line}: [{severity}] {id}: {message}")
    end
    return sys.try(tool .. " " .. sys.join(command))
end

return function(cfg, args)
    local options = parse(cfg, args)
    local failed = {}
    for _, name in ipairs(ORDER) do
        if not options.skip[name] and not CHECKS[name](options) then
            failed[#failed + 1] = name
        end
    end
    if #failed > 0 then error("check failed: " .. table.concat(failed, ", "), 0) end
end
