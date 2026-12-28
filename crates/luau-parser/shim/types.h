#pragma once

#include "lines.h"
#include "syntax.h"

#include "Luau/Ast.h"

#include <vector>

namespace tempr
{

std::vector<TypeSpan> collectTypes(Luau::AstStatBlock* root, const LineTable& lines);

} // namespace tempr
