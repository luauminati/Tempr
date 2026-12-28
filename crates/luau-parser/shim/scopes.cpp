#include "scopes.h"

#include "Luau/DenseHash.h"

#include <utility>

using namespace Luau;

namespace tempr
{

namespace
{

class ScopeCollector : public AstVisitor
{
public:
    explicit ScopeCollector(const LineTable& lines)
        : lines(lines)
    {
    }

    Scopes scopes;

    using AstVisitor::visit;

    bool visit(AstStatBlock* node) override
    {
        Position outerEnd = std::exchange(scopeEnd, node->location.end);
        statements(node);
        scopeEnd = outerEnd;
        return false;
    }

    bool visit(AstStatRepeat* node) override
    {
        Position outerEnd = std::exchange(scopeEnd, node->location.end);
        statements(node->body);
        node->condition->visit(this);
        scopeEnd = outerEnd;
        return false;
    }

    bool visit(AstStatLocal* node) override
    {
        for (AstLocal* local : node->vars)
            declare(local, node->location.end, scopeEnd);

        return true;
    }

    bool visit(AstStatLocalFunction* node) override
    {
        declare(node->name, node->name->location.begin, scopeEnd);
        return true;
    }

    bool visit(AstExprFunction* node) override
    {
        for (AstLocal* parameter : node->args)
            declare(parameter, parameter->location.begin, node->body->location.end);

        return true;
    }

    bool visit(AstStatFor* node) override
    {
        declare(node->var, node->body->location);
        return true;
    }

    bool visit(AstStatForIn* node) override
    {
        for (AstLocal* local : node->vars)
            declare(local, node->body->location);

        return true;
    }

    bool visit(AstStatIf* node) override
    {
        if (node->conditionLocal)
            declare(node->conditionLocal, node->thenbody->location.begin, node->location.end);

        return true;
    }

    bool visit(AstExprIfElse* node) override
    {
        if (node->conditionLocal)
            declare(node->conditionLocal, node->trueExpr->location.begin, node->location.end);

        return true;
    }

    bool visit(AstStatClass* node) override
    {
        use(node->name, node->name->location);

        for (const AstClassMember& member : node->members)
        {
            const AstClassMethod* method = member.get_if<AstClassMethod>();

            if (method && method->function->args.size > 0 && method->function->args.data[0]->name == "self")
                selfParameters.insert(method->function->args.data[0]);
        }

        return true;
    }

    bool visit(AstExprLocal* node) override
    {
        use(node->local, node->location);
        return false;
    }

    bool visit(AstExprGlobal* node) override
    {
        use(nullptr, node->location);
        return false;
    }

    // AstVisitor skips the type arguments of a method.
    bool visit(AstExprCall* node) override
    {
        for (const AstTypeOrPack& argument : node->typeArguments)
        {
            if (argument.type)
                argument.type->visit(this);
            else
                argument.typePack->visit(this);
        }

        return true;
    }

    bool visit(AstType*) override
    {
        return true;
    }

    bool visit(AstTypePack*) override
    {
        return true;
    }

    bool visit(AstTypeReference* node) override
    {
        if (node->prefix)
            use(node->prefixLocal, *node->prefixLocation);

        return true;
    }

private:
    const LineTable& lines;
    DenseHashMap<AstLocal*, uint32_t> indices;
    DenseHashSet<AstLocal*> selfParameters;
    Position scopeEnd{0, 0};

    void statements(AstStatBlock* block)
    {
        for (AstStat* statement : block->body)
            statement->visit(this);
    }

    void declare(AstLocal* local, const Location& visible)
    {
        declare(local, visible.begin, visible.end);
    }

    // Other files see the names of exported locals, and the first parameter of
    // a class method must be called self.
    void declare(AstLocal* local, Position visibleFrom, Position visibleUntil)
    {
        if (!local->isExported && !selfParameters.contains(local))
        {
            indices[local] = uint32_t(scopes.locals.size());
            scopes.locals.push_back({lines.offset(visibleFrom), lines.offset(visibleUntil)});
        }

        use(local, local->location);
    }

    void use(AstLocal* local, const Location& location)
    {
        const uint32_t* index = local ? indices.find(local) : nullptr;
        scopes.names.push_back({lines.offset(location.begin), index ? *index : NO_LOCAL});
    }
};

} // namespace

Scopes collectScopes(AstStatBlock* root, const LineTable& lines)
{
    ScopeCollector collector(lines);
    root->visit(&collector);
    return std::move(collector.scopes);
}

} // namespace tempr
