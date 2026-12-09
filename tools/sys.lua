local M = {}

local BATCH_LIMIT = 6000
local ECHO_LIMIT = 160

M.windows = jit.os == "Windows"

function M.quote(text)
    return '"' .. (text:gsub('"', '\\"')) .. '"'
end

function M.shq(text)
    return "'" .. (text:gsub("'", "'\\''")) .. "'"
end

function M.join(parts)
    local quoted = {}
    for i, part in ipairs(parts) do quoted[i] = M.quote(part) end
    return table.concat(quoted, " ")
end

function M.slash(path)
    return (path:gsub("\\", "/"))
end

local function shell(cmd)
    return M.windows and ('"' .. cmd .. '"') or cmd
end

function M.try(cmd)
    print("+ " .. (#cmd > ECHO_LIMIT and cmd:sub(1, ECHO_LIMIT) .. "..." or cmd))
    local result = os.execute(shell(cmd))
    return result == 0 or result == true
end

function M.run(cmd)
    if not M.try(cmd) then error("command failed: " .. cmd, 0) end
    return true
end

function M.lines(cmd)
    local silence = M.windows and " 2>nul" or " 2>/dev/null"
    local handle = assert(io.popen(shell(cmd .. silence)))
    local result = {}
    for line in handle:lines() do result[#result + 1] = (line:gsub("\r$", "")) end
    handle:close()
    return result
end

function M.which(name)
    return M.lines((M.windows and "where " or "command -v ") .. name)[1]
end

function M.find_tool(candidates)
    for _, name in ipairs(candidates) do
        if M.which(name) then return name end
    end
end

function M.cwd()
    return M.slash(M.lines(M.windows and "cd" or "pwd -P")[1])
end

function M.cpu_count()
    if M.windows then return tonumber(os.getenv("NUMBER_OF_PROCESSORS")) or 1 end
    return tonumber(M.lines("getconf _NPROCESSORS_ONLN")[1]) or 1
end

function M.exists(path)
    local file = io.open(path, "rb")
    if file then file:close() end
    return file ~= nil
end

function M.write(path, content)
    local file = assert(io.open(path, "wb"))
    file:write(content)
    file:close()
end

function M.list(dir)
    local cmd = M.windows
        and ("dir /b /s /a-d " .. M.quote((dir:gsub("/", "\\"))))
        or ("find -L " .. M.quote(dir) .. " -type f")
    local result = M.lines(cmd)
    for i, path in ipairs(result) do result[i] = M.slash(path) end
    return result
end

function M.files(extensions)
    local wanted = {}
    for _, extension in ipairs(extensions) do wanted[extension] = true end
    local result = {}
    for _, path in ipairs(M.lines("git -c core.quotepath=off ls-files -co --exclude-standard")) do
        local extension = path:match("%.([^./]+)$")
        if extension and wanted[extension:lower()] and M.exists(path) then
            result[#result + 1] = path
        end
    end
    table.sort(result)
    return result
end

function M.with_env(vars, cmd)
    local assignments = {}
    for name, value in pairs(vars) do
        assignments[#assignments + 1] = M.windows
            and ('set "%s=%s"&& '):format(name, value)
            or ("%s=%s "):format(name, M.shq(value))
    end
    return table.concat(assignments) .. cmd
end

function M.batch(prefix, items, suffix, runner)
    suffix = suffix or ""
    local base = #prefix + #suffix
    local ok, chunk, size = true, {}, base
    local function flush()
        if #chunk == 0 then return end
        ok = runner(prefix .. " " .. table.concat(chunk, " ") .. suffix) and ok
        chunk, size = {}, base
    end
    for _, item in ipairs(items) do
        local quoted = M.quote(item)
        if size + #quoted + 1 > BATCH_LIMIT then flush() end
        chunk[#chunk + 1] = quoted
        size = size + #quoted + 1
    end
    flush()
    return ok
end

function M.mkdir(path)
    M.run("cmake -E make_directory " .. M.quote(path))
end

function M.remove(path)
    M.run("cmake -E rm -rf " .. M.quote(path))
end

function M.remove_files(paths)
    M.batch("cmake -E rm -f", paths, "", M.run)
end

function M.copy(source, destination)
    M.run(("cmake -E copy %s %s"):format(M.quote(source), M.quote(destination)))
end

function M.copy_into(paths, dir)
    M.mkdir(dir)
    M.batch("cmake -E copy", paths, " " .. M.quote(dir), M.run)
end

function M.copy_tree(source, destination)
    M.run(("cmake -E copy_directory %s %s"):format(M.quote(source), M.quote(destination)))
end

return M
