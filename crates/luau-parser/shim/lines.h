#pragma once

#include "Luau/Location.h"

#include <cstdint>
#include <cstring>
#include <vector>

namespace tempr
{

class LineTable
{
public:
    LineTable(const char* source, size_t size)
    {
        const char* end = source + size;
        const char* line = source;

        while (const void* newline = memchr(line, '\n', end - line))
        {
            line = static_cast<const char*>(newline) + 1;
            starts.push_back(uint32_t(line - source));
        }
    }

    uint32_t offset(Luau::Position position) const
    {
        return starts[position.line] + position.column;
    }

private:
    std::vector<uint32_t> starts{0};
};

} // namespace tempr
