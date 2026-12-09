local sys = require("tools.sys")
local files = require("tools.files")

local RUNTIME_DLLS = { "libgcc_s_seh-1.dll", "libwinpthread-1.dll", "libstdc++-6.dll", "lua51.dll" }

local SYSTEM_DLLS = {}
for name in ([[
advapi32 authz avrt bcrypt bcryptprimitives cfgmgr32 comctl32 comdlg32 crypt32 d3d9 d3d11 d3d12
d3dcompiler_47 dnsapi dwmapi dwrite dxgi dxva2 gdi32 gdiplus imm32 iphlpapi kernel32 mpr msimg32
msvcp_win msvcrt mf mfplat mfreadwrite ncrypt netapi32 ntdll ole32 oleaut32 opengl32 powrprof
propsys rpcrt4 secur32 setupapi shcore shell32 shlwapi user32 userenv usp10 uxtheme version
winhttp wininet winmm ws2_32 wsock32 wtsapi32
]]):gmatch("%S+") do
    SYSTEM_DLLS[name .. ".dll"] = true
end
SYSTEM_DLLS["winspool.drv"] = true

local M = {}

local function search_dirs()
    local dirs = {}
    for _, variable in ipairs({ "MINGW_PREFIX", "MSYSTEM_PREFIX" }) do
        local prefix = os.getenv(variable)
        if prefix then dirs[#dirs + 1] = sys.slash(prefix) .. "/bin" end
    end
    for dir in (os.getenv("PATH") or ""):gmatch("[^;]+") do
        dirs[#dirs + 1] = sys.slash(dir)
    end
    return dirs
end

local function find_runtime(name)
    for _, dir in ipairs(search_dirs()) do
        local candidate = dir .. "/" .. name
        if sys.exists(candidate) then return candidate end
    end
end

local function is_system(name)
    local lower = name:lower()
    if lower:match("^api%-ms%-win%-") or lower:match("^ext%-ms%-win%-") or SYSTEM_DLLS[lower] then
        return true
    end
    local windir = os.getenv("WINDIR") or os.getenv("SystemRoot")
    return windir ~= nil
        and (sys.exists(windir .. "/System32/" .. name) or sys.exists(windir .. "/SysWOW64/" .. name))
end

function M.bundle_runtime(output_dir)
    for _, name in ipairs(RUNTIME_DLLS) do
        local source = find_runtime(name) or error("runtime DLL not found: " .. name, 0)
        sys.copy(source, output_dir .. "/" .. name)
    end
end

local function packaged_binaries(output_dir)
    local result = {}
    for _, relative in ipairs(files.relative(output_dir)) do
        local lower = relative:lower()
        if not lower:match("^carla/") and (lower:match("%.exe$") or lower:match("%.dll$")) then
            result[#result + 1] = output_dir .. "/" .. relative
        end
    end
    return result
end

local function imports(binary)
    local result = {}
    for _, line in ipairs(sys.lines("objdump -p " .. sys.quote(binary))) do
        result[#result + 1] = line:match("DLL Name:%s*(%S+)")
    end
    return result
end

function M.bundle_dependencies(output_dir)
    if not sys.which("objdump") then error("objdump not found", 0) end
    local scanned, unresolved = {}, {}
    repeat
        local copied = false
        for _, binary in ipairs(packaged_binaries(output_dir)) do
            if not scanned[binary:lower()] then
                scanned[binary:lower()] = true
                for _, name in ipairs(imports(binary)) do
                    local destination = output_dir .. "/" .. name
                    if not is_system(name) and not sys.exists(destination) then
                        local source = find_runtime(name)
                        if source then
                            sys.copy(source, destination)
                            copied = true
                        else
                            unresolved[#unresolved + 1] = name
                        end
                    end
                end
            end
        end
    until not copied
    if #unresolved > 0 then
        error("dependency DLLs not found: " .. table.concat(unresolved, ", "), 0)
    end
end

return M
