#pragma once

namespace zexium {
#ifndef ZEXIUM_VERSION_MAJOR
constexpr int VERSION_MAJOR = 0;
#else
constexpr int VERSION_MAJOR = ZEXIUM_VERSION_MAJOR;
#endif

#ifndef ZEXIUM_VERSION_MINOR
constexpr int VERSION_MINOR = 0;
#else
constexpr int VERSION_MINOR = ZEXIUM_VERSION_MINOR;
#endif

#ifndef ZEXIUM_VERSION_PATCH
constexpr int VERSION_PATCH = 0;
#else
constexpr int VERSION_PATCH = ZEXIUM_VERSION_PATCH;
#endif

#ifndef ZEXIUM_VERSION_STRING
constexpr const char *VERSION_STRING = "0.0.0";
#else
constexpr const char *VERSION_STRING = ZEXIUM_VERSION_STRING;
#endif

#ifndef ZEXIUM_VERSION_CODENAME
constexpr const char *VERSION_CODENAME = "Unstable";
#else
constexpr const char *VERSION_CODENAME = ZEXIUM_VERSION_CODENAME;
#endif
} // namespace zexium
