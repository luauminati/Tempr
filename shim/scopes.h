#pragma once

#include "lines.h"
#include "syntax.h"

#include "Luau/Ast.h"

#include <vector>

namespace tempr
{

struct Scopes
{
    std::vector<Local> locals;
    std::vector<Name> names;
};

Scopes collectScopes(Luau::AstStatBlock* root, const LineTable& lines);

} // namespace tempr
