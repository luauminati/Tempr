#include "types.h"

#include <algorithm>

using namespace Luau;

namespace tempr
{

namespace
{

class TypeCollector : public AstVisitor
{
public:
    explicit TypeCollector(const LineTable& lines)
        : lines(lines)
    {
    }

    std::vector<TypeSpan> spans;

    using AstVisitor::visit;

    bool visit(AstStatTypeAlias* node) override
    {
        return add(node->location);
    }

    bool visit(AstStatTypeFunction* node) override
    {
        return add(node->location);
    }

    bool visit(AstStatDeclareGlobal*) override
    {
        return false;
    }

    bool visit(AstStatDeclareFunction*) override
    {
        return false;
    }

    bool visit(AstStatDeclareExternType*) override
    {
        return false;
    }

    bool visit(AstStatClass*) override
    {
        return false;
    }

    bool visit(AstType* node) override
    {
        return add(node->location);
    }

    bool visit(AstTypePack* node) override
    {
        return add(node->location);
    }

    bool visit(AstExprFunction* node) override
    {
        Position parameters = node->argLocation->begin;
        Position generics = parameters;

        if (node->generics.size > 0)
            generics = node->generics.data[0]->location.begin;
        if (node->genericPacks.size > 0)
            generics = std::min(generics, node->genericPacks.data[0]->location.begin);
        if (generics < parameters)
            add({generics, parameters});

        return true;
    }

    bool visit(AstExprTypeAssertion* node) override
    {
        node->expr->visit(this);
        add(node->annotation->location);
        spans.back().castStart = lines.offset(node->location.begin);
        return false;
    }

    bool visit(AstExprInstantiate* node) override
    {
        node->expr->visit(this);
        return add({node->expr->location.end, node->location.end});
    }

    bool visit(AstExprCall* node) override
    {
        node->func->visit(this);

        if (node->typeArguments.size > 0)
        {
            Position end = node->argLocation.begin;

            // The position is behind a parenthesis or brace, if there is one.
            if (!hasBareString(node))
                end.column -= 1;

            add({node->func->location.end, end});
        }

        for (AstExpr* argument : node->args)
            argument->visit(this);

        return false;
    }

private:
    const LineTable& lines;

    static bool hasBareString(AstExprCall* node)
    {
        return !node->tableCall && node->args.size == 1 && node->args.data[0]->location.end == node->location.end;
    }

    bool add(const Location& location)
    {
        spans.push_back({lines.offset(location.begin), lines.offset(location.end), NO_CAST});
        return false;
    }
};

} // namespace

std::vector<TypeSpan> collectTypes(AstStatBlock* root, const LineTable& lines)
{
    TypeCollector collector(lines);
    root->visit(&collector);
    return std::move(collector.spans);
}

} // namespace tempr
