#pragma once

#include "Luau/Ast.h"

#include <cstdint>
#include <vector>

namespace shim
{

std::vector<uint8_t> writeTree(Luau::AstStatBlock* root);

} // namespace shim
