-- Zexium build wrapper (invoked from justfile).
-- Usage: lua scripts/build.lua <task> [args...]
-- Tasks: check, clippy, fmt, fmt-check, test, build, build-release, run, lint

local task = arg and arg[1] or "check"
local extra = {}
for i = 2, #(arg or {}) do
    extra[#extra + 1] = arg[i]
end

local function quote(s)
    if s:match("^[%w%-%._/:=]+$") then
        return s
    end
    return "'" .. s:gsub("'", "'\\''") .. "'"
end

local function run(cmd)
    local parts = {}
    for _, p in ipairs(cmd) do
        parts[#parts + 1] = quote(p)
    end
    local line = table.concat(parts, " ")
    io.stderr:write("+ " .. line .. "\n")
    local ok, _, code = os.execute(line)
    if ok == true or ok == 0 then
        return
    end
    os.exit(code or 1)
end

local function cargo(...)
    local cmd = { "cargo", ... }
    for _, p in ipairs(extra) do
        cmd[#cmd + 1] = p
    end
    run(cmd)
end

if task == "check" then
    cargo("check", "--workspace", "--all-targets", "--all-features")
elseif task == "clippy" then
    cargo("clippy", "--workspace", "--all-targets", "--all-features", "--", "-D", "warnings")
elseif task == "fmt" then
    cargo("fmt", "--all")
elseif task == "fmt-check" then
    cargo("fmt", "--all", "--", "--check")
elseif task == "test" then
    cargo("test", "--workspace", "--all-features")
elseif task == "build" then
    run({ "cargo", "xtask", "build" })
elseif task == "build-release" then
    run({ "cargo", "xtask", "build", "--release" })
elseif task == "run" then
    run({ "cargo", "xtask", "run" })
elseif task == "lint" then
    run({ "cargo", "xtask", "lint" })
else
    io.stderr:write("unknown task: " .. task .. "\n")
    os.exit(2)
end
