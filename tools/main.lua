local sys = require("tools.sys")
local config = require("tools.config")

local function run_script(path, args)
    sys.run("luajit " .. sys.quote(path) .. " " .. sys.join(args))
end

local COMMANDS = {
    prepare = function()
        require("tools.build").prepare(config.load({}))
    end,
    build = function(args)
        local cfg = config.load({ mode = args[1], version = args[2], codename = args[3] })
        require("tools.build").build(cfg)
    end,
    run = function(args)
        require("tools.build").run(config.load({}), args)
    end,
    check = function(args)
        require("tools.check")(config.load({}), args)
    end,
    clean = function(args)
        local scope = args[1] or "build"
        if scope == "comments" then return run_script("tools/clean.lua", {}) end
        if scope ~= "build" then error("scope must be build or comments", 0) end
        require("tools.build").clean(config.load({}))
    end,
    fmt = function()
        require("tools.fmt")(config.load({}))
    end,
    export = function(args)
        run_script("tools/export.lua", args)
    end,
}

local function main(argv)
    local command = COMMANDS[argv[1]]
        or error("usage: just <prepare|build|run|check|clean|fmt|export>", 0)
    command({ unpack(argv, 2) })
end

local ok, message = pcall(main, arg)
if not ok then
    io.stderr:write("error: " .. tostring(message) .. "\n")
    os.exit(1)
end
