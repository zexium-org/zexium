#pragma once

namespace zexium {
#ifndef zexium_VERSION_MAJOR
constexpr int VERSION_MAJOR = 0;
#else
constexpr int VERSION_MAJOR = zexium_VERSION_MAJOR;
#endif

#ifndef zexium_VERSION_MINOR
constexpr int VERSION_MINOR = 0;
#else
constexpr int VERSION_MINOR = zexium_VERSION_MINOR;
#endif

#ifndef zexium_VERSION_PATCH
constexpr int VERSION_PATCH = 0;
#else
constexpr int VERSION_PATCH = zexium_VERSION_PATCH;
#endif

#ifndef zexium_VERSION_STRING
constexpr const char *VERSION_STRING = "0.0.0";
#else
constexpr const char *VERSION_STRING = zexium_VERSION_STRING;
#endif

#ifndef zexium_VERSION_CODENAME
constexpr const char *VERSION_CODENAME = "Unstable";
#else
constexpr const char *VERSION_CODENAME = zexium_VERSION_CODENAME;
#endif
} // namespace zexium
