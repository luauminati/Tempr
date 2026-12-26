#include "nodes.h"

#include <type_traits>
#include <utility>

using namespace Luau;

namespace tempr
{

namespace
{

AstExpr* ungrouped(AstExpr* expression)
{
    while (AstExprGroup* group = expression->as<AstExprGroup>())
        expression = group->expr;

    return expression;
}

bool isGroupedUnary(AstExpr* expression, AstExprUnary::Op op)
{
    if (!expression->is<AstExprGroup>())
        return false;

    AstExprUnary* unary = ungrouped(expression)->as<AstExprUnary>();
    return unary && unary->op == op;
}

// Whether parentheses keep a minus sign apart from what it negates. The
// compiler folds -5i, but not -(5i).
bool isGroupedNumber(AstExpr* expression)
{
    return isGroupedUnary(expression, AstExprUnary::Op::Minus) ||
           (expression->is<AstExprGroup>() && ungrouped(expression)->is<AstExprConstantInteger>());
}

template<typename... Types>
bool isAny(AstExpr* expression)
{
    return (expression->is<Types>() || ...);
}

// Whether an operator after the expression could become part of its end, as in
// not if a then b else c.
bool isOpenEnded(AstExpr* expression)
{
    if (AstExprUnary* unary = expression->as<AstExprUnary>())
        return isOpenEnded(unary->expr);

    if (AstExprBinary* binary = expression->as<AstExprBinary>())
        return isOpenEnded(binary->right);

    return isAny<AstExprIfElse, AstExprTypeAssertion>(expression);
}

bool isSelfContained(AstExpr* expression)
{
    return !isOpenEnded(expression) && isAny<
        AstExprGroup,
        AstExprConstantNil,
        AstExprConstantBool,
        AstExprConstantNumber,
        AstExprConstantInteger,
        AstExprConstantString,
        AstExprInterpString,
        AstExprLocal,
        AstExprGlobal,
        AstExprIndexName,
        AstExprIndexExpr,
        AstExprFunction,
        AstExprTable,
        AstExprUnary>(expression);
}

int32_t precedence(AstExprBinary::Op op)
{
    switch (op)
    {
    case AstExprBinary::Or:
        return 1;
    case AstExprBinary::And:
        return 2;
    case AstExprBinary::Concat:
        return -4;
    case AstExprBinary::Add:
    case AstExprBinary::Sub:
        return 5;
    case AstExprBinary::Mul:
    case AstExprBinary::Div:
    case AstExprBinary::FloorDiv:
    case AstExprBinary::Mod:
        return 6;
    case AstExprBinary::Pow:
        return -7;
    default:
        return 3;
    }
}

// FNV-1a
int32_t hash(const AstArray<char>& text)
{
    uint32_t result = 2166136261;

    for (char character : text)
        result = (result ^ uint8_t(character)) * 16777619;

    return int32_t(result);
}

class NodeCollector : public AstVisitor
{
public:
    NodeCollector(const LineTable& lines, std::vector<Node>& nodes)
        : lines(lines)
        , nodes(nodes)
    {
    }

    using AstVisitor::visit;

    bool visit(AstStatBlock* block) override
    {
        add(
            NodeKind::Block,
            [&]
            {
                for (AstStat* statement : block->body)
                {
                    size_t index = nodes.size();

                    if (statement->is<AstStatBlock>())
                        add(NodeKind::Do, statement);
                    else
                        statement->visit(this);

                    nodes[index].offset = lines.offset(statement->location.end);
                }
            }
        );
        return false;
    }

    bool visit(AstStatIf* node) override
    {
        add(
            NodeKind::If,
            [&]
            {
                binding(node->conditionLocal);
                condition(node->condition);
                node->thenbody->visit(this);

                if (node->elsebody)
                    node->elsebody->visit(this);
            }
        );
        return false;
    }

    bool visit(AstStatWhile* node) override
    {
        add(
            NodeKind::While,
            [&]
            {
                condition(node->condition);
                node->body->visit(this);
            }
        );
        return false;
    }

    bool visit(AstStatRepeat* node) override
    {
        add(
            NodeKind::Repeat,
            [&]
            {
                node->body->visit(this);
                condition(node->condition);
            }
        );
        return false;
    }

    bool visit(AstStatFor* node) override
    {
        add(
            NodeKind::NumericFor,
            [&]
            {
                binding(node->var);
                node->from->visit(this);
                node->to->visit(this);

                if (node->step)
                    node->step->visit(this);

                node->body->visit(this);
            }
        );
        return false;
    }

    bool visit(AstStatForIn* node) override
    {
        add(
            NodeKind::GenericFor,
            [&]
            {
                bindings(node->vars);
                values(node->values);
                node->body->visit(this);
            }
        );
        return false;
    }

    bool visit(AstStatReturn* node) override
    {
        add(NodeKind::Return, [&] { values(node->list); });
        return false;
    }

    bool visit(AstStatBreak*) override
    {
        return leaf(NodeKind::Jump);
    }

    bool visit(AstStatContinue*) override
    {
        return leaf(NodeKind::Jump);
    }

    bool visit(AstStatLocal* node) override
    {
        add(
            NodeKind::Local,
            [&]
            {
                bindings(node->vars);
                values(node->values, node->vars.size);
            }
        );
        return false;
    }

    bool visit(AstStatAssign* node) override
    {
        add(
            NodeKind::Assignment,
            [&]
            {
                expressions(node->vars);
                values(node->values, node->vars.size);
            }
        );
        return false;
    }

    bool visit(AstStatCompoundAssign* node) override
    {
        add(
            NodeKind::Assignment,
            [&]
            {
                node->var->visit(this);
                node->value->visit(this);
            }
        );
        return false;
    }

    bool visit(AstStatExpr* node) override
    {
        add(NodeKind::CallStatement, node->expr);
        return false;
    }

    bool visit(AstStatFunction* node) override
    {
        add(
            NodeKind::FunctionStatement,
            [&]
            {
                node->name->visit(this);
                node->func->visit(this);
            }
        );
        return false;
    }

    bool visit(AstStatLocalFunction* node) override
    {
        add(NodeKind::FunctionStatement, node->func);
        return false;
    }

    bool visit(AstStatTypeAlias* node) override
    {
        add(
            NodeKind::TypeAlias,
            [&]
            {
                defaults(node->generics);
                defaults(node->genericPacks);
                node->type->visit(this);
            },
            node->exported
        );
        return false;
    }

    bool visit(AstStatTypeFunction* node) override
    {
        add(NodeKind::TypeFunction, node->body);
        return false;
    }

    bool visit(AstStatClass* node) override
    {
        add(
            NodeKind::Class,
            [&]
            {
                if (node->super)
                    node->super->visit(this);

                for (const AstClassMember& member : node->members)
                    classMember(member);
            }
        );
        return false;
    }

    bool visit(AstStat* node) override
    {
        return verbatim(node);
    }

    bool visit(AstExpr*) override
    {
        return leaf(NodeKind::Atom);
    }

    bool visit(AstExprConstantString* node) override
    {
        return leaf(NodeKind::String, hash(node->value));
    }

    bool visit(AstExprLocal*) override
    {
        return leaf(NodeKind::Name);
    }

    bool visit(AstExprGlobal*) override
    {
        return leaf(NodeKind::Name);
    }

    bool visit(AstExprGroup* node) override
    {
        if (isSelfContained(node->expr))
        {
            if (node == lastValue)
                lastValue = node->expr;

            group(NodeKind::RedundantGroup, node, node->expr);
        }
        else
            group(NodeKind::Group, node, node->expr, limitsValues(node));

        return false;
    }

    bool visit(AstExprIndexName* node) override
    {
        add(node->op == ':' ? NodeKind::Method : NodeKind::Field, [&] { operand(node->expr); });
        return false;
    }

    bool visit(AstExprIndexExpr* node) override
    {
        add(
            NodeKind::Index,
            [&]
            {
                operand(node->expr);
                node->index->visit(this);
            }
        );
        return false;
    }

    bool visit(AstExprCall* node) override
    {
        add(
            NodeKind::Call,
            [&]
            {
                if (node->typeArguments.size > 0)
                    instantiate(node->func, node->typeArguments);
                else
                    operand(node->func);

                values(node->args);
            },
            0,
            lines.offset(node->argLocation.begin)
        );
        return false;
    }

    bool visit(AstExprInstantiate* node) override
    {
        instantiate(node->expr, node->typeArguments);
        return false;
    }

    bool visit(AstExprFunction* node) override
    {
        add(
            NodeKind::Function,
            [&]
            {
                bindings(node->args);

                if (node->varargAnnotation)
                    varargBinding(node->varargAnnotation);
                if (node->returnAnnotation)
                    node->returnAnnotation->visit(this);

                node->body->visit(this);
            }
        );
        return false;
    }

    bool visit(AstExprTable* node) override
    {
        add(
            NodeKind::Table,
            [&]
            {
                for (const AstExprTable::Item& item : node->items)
                {
                    switch (item.kind)
                    {
                    case AstExprTable::Item::Kind::List:
                        if (&item == node->items.end() - 1)
                            lastValue = item.value;

                        item.value->visit(this);
                        break;
                    case AstExprTable::Item::Kind::Record:
                        add(NodeKind::NamedItem, item.value);
                        break;
                    case AstExprTable::Item::Kind::General:
                        add(
                            NodeKind::KeyedItem,
                            [&]
                            {
                                item.key->visit(this);
                                item.value->visit(this);
                            }
                        );
                        break;
                    }
                }
            }
        );
        return false;
    }

    bool visit(AstExprUnary* node) override
    {
        add(
            NodeKind::Unary,
            [&]
            {
                if (node->op == AstExprUnary::Op::Minus && isGroupedNumber(node->expr))
                    operand(node->expr);
                else
                    node->expr->visit(this);
            }
        );
        return false;
    }

    bool visit(AstExprBinary* node) override
    {
        add(
            NodeKind::Binary,
            [&]
            {
                binaryOperand(node->left, node->op);
                binaryOperand(node->right, node->op);
            },
            precedence(node->op)
        );
        return false;
    }

    bool visit(AstExprTypeAssertion* node) override
    {
        add(
            NodeKind::Cast,
            [&]
            {
                operand(node->expr);
                node->annotation->visit(this);
            },
            limitsValues(node),
            lines.offset(node->location.begin)
        );
        return false;
    }

    bool visit(AstExprIfElse* node) override
    {
        add(
            NodeKind::Conditional,
            [&]
            {
                binding(node->conditionLocal);
                condition(node->condition);
                node->trueExpr->visit(this);
                node->falseExpr->visit(this);
            }
        );
        return false;
    }

    bool visit(AstExprInterpString* node) override
    {
        add(NodeKind::InterpolatedString, [&] { expressions(node->expressions); });
        return false;
    }

    bool visit(AstType* node) override
    {
        return verbatim(node);
    }

    bool visit(AstTypeReference* node) override
    {
        add(NodeKind::TypeReference, [&] { typeArguments(node->parameters); }, node->hasParameterList);
        return false;
    }

    bool visit(AstTypeSingletonBool*) override
    {
        return leaf(NodeKind::TypeSingleton);
    }

    bool visit(AstTypeSingletonString* node) override
    {
        return leaf(NodeKind::TypeSingleton, hash(node->value));
    }

    bool visit(AstTypeTable* node) override
    {
        const AstTableIndexer* indexer = node->indexer;
        bool isArray = node->props.size == 0 && indexer && indexer->location.begin == indexer->resultType->location.begin;

        if (isArray)
        {
            add(NodeKind::TypeArray, indexer->resultType);
            return false;
        }

        add(
            NodeKind::TypeTable,
            [&]
            {
                for (const AstTableProp& property : node->props)
                {
                    if (indexer && indexer->location.begin < property.location.begin)
                        typeIndexer(std::exchange(indexer, nullptr));

                    add(NodeKind::TypeProperty, property.type);
                }

                if (indexer)
                    typeIndexer(indexer);
            }
        );
        return false;
    }

    bool visit(AstTypeFunction* node) override
    {
        add(
            NodeKind::TypeCallback,
            [&]
            {
                typeList(node->argTypes);
                node->returnTypes->visit(this);
            }
        );
        return false;
    }

    bool visit(AstTypeTypeof* node) override
    {
        add(NodeKind::Typeof, node->expr);
        return false;
    }

    bool visit(AstTypeOptional*) override
    {
        return leaf(NodeKind::Optional);
    }

    bool visit(AstTypeUnion* node) override
    {
        add(NodeKind::Union, [&] { types(node->types); });
        return false;
    }

    bool visit(AstTypeIntersection* node) override
    {
        add(NodeKind::Intersection, [&] { types(node->types); });
        return false;
    }

    bool visit(AstTypeGroup* node) override
    {
        add(NodeKind::TypeGroup, node->type);
        return false;
    }

    bool visit(AstTypePackExplicit* node) override
    {
        const AstTypeList& list = node->typeList;
        bool isBare = list.types.size == 1 && !list.tailType && list.types.data[0]->location.begin == node->location.begin;

        add(isBare ? NodeKind::BareTypePack : NodeKind::TypePack, [&] { typeList(list); });
        return false;
    }

    bool visit(AstTypePackVariadic* node) override
    {
        add(NodeKind::VariadicPack, node->variadicType);
        return false;
    }

    bool visit(AstTypePackGeneric*) override
    {
        return leaf(NodeKind::GenericPack);
    }

private:
    const LineTable& lines;
    std::vector<Node>& nodes;
    const AstExpr* lastValue = nullptr;

    template<typename Children>
    void add(NodeKind kind, const Children& children, int32_t value = 0, uint32_t offset = 0)
    {
        size_t index = nodes.size();
        nodes.push_back({kind, 0, value, offset});

        if constexpr (std::is_invocable_v<Children>)
            children();
        else
            children->visit(this);

        nodes[index].end = uint32_t(nodes.size());
    }

    bool leaf(NodeKind kind, int32_t value = 0)
    {
        add(kind, [] {}, value);
        return false;
    }

    bool verbatim(AstNode* node)
    {
        add(NodeKind::Verbatim, [] {}, 0, lines.offset(node->location.end));
        return false;
    }

    template<typename Children>
    void group(NodeKind kind, AstExprGroup* node, const Children& children, bool isLimiting = false)
    {
        add(kind, children, isLimiting, lines.offset(node->location.begin) + 1);
    }

    void classMember(const AstClassMember& member)
    {
        if (const AstClassMethod* method = member.get_if<AstClassMethod>())
        {
            add(NodeKind::ClassMethod, method->function);
            return;
        }

        const AstClassProperty* property = member.get_if<AstClassProperty>();

        add(
            NodeKind::ClassProperty,
            [&]
            {
                if (property->ty)
                    property->ty->visit(this);
            }
        );
    }

    void binding(AstLocal* local)
    {
        if (local && local->annotation)
            local->annotation->visit(this);
    }

    void varargBinding(AstTypePack* annotation)
    {
        if (auto variadic = annotation->as<AstTypePackVariadic>())
            variadic->variadicType->visit(this);
        else
            annotation->visit(this);
    }

    void bindings(const AstArray<AstLocal*>& locals)
    {
        for (AstLocal* local : locals)
            binding(local);
    }

    void expressions(const AstArray<AstExpr*>& list)
    {
        for (AstExpr* expression : list)
            expression->visit(this);
    }

    void values(const AstArray<AstExpr*>& list, size_t targets = SIZE_MAX)
    {
        for (AstExpr* expression : list)
        {
            if (list.size < targets && expression == list.data[list.size - 1])
                lastValue = expression;

            expression->visit(this);
        }
    }

    bool limitsValues(AstExpr* expression) const
    {
        if (expression != lastValue)
            return false;

        AstExpr* content = expression;

        while (true)
        {
            if (AstExprGroup* group = content->as<AstExprGroup>())
                content = group->expr;
            else if (AstExprTypeAssertion* cast = content->as<AstExprTypeAssertion>())
                content = cast->expr;
            else
                return isAny<AstExprCall, AstExprVarargs>(content);
        }
    }

    void operand(AstExpr* expression)
    {
        if (AstExprGroup* node = expression->as<AstExprGroup>())
            group(NodeKind::Group, node, node->expr);
        else
            expression->visit(this);
    }

    // Parentheses around a unary operator matter next to a power, and around
    // a negative number they are easier to read in arithmetic: a - (-1).
    void binaryOperand(AstExpr* expression, AstExprBinary::Op op)
    {
        bool isPower = op == AstExprBinary::Pow;
        bool isArithmetic = op < AstExprBinary::CompareNe;
        bool isNegation = isGroupedUnary(expression, AstExprUnary::Op::Minus);
        bool isNotOrLength = isGroupedUnary(expression, AstExprUnary::Op::Not) || isGroupedUnary(expression, AstExprUnary::Op::Len);

        if ((isArithmetic && isNegation) || (isPower && isNotOrLength))
            operand(expression);
        else
            expression->visit(this);
    }

    void condition(AstExpr* expression)
    {
        AstExprGroup* node = expression->as<AstExprGroup>();

        if (node && !node->expr->is<AstExprIfElse>())
            group(NodeKind::RedundantGroup, node, [&] { condition(node->expr); });
        else
            expression->visit(this);
    }

    void instantiate(AstExpr* expression, const AstArray<AstTypeOrPack>& arguments)
    {
        add(
            NodeKind::Instantiate,
            [&]
            {
                operand(expression);
                typeArguments(arguments);
            }
        );
    }

    template<typename Generic>
    void defaults(const AstArray<Generic*>& generics)
    {
        for (Generic* generic : generics)
            if (generic->defaultValue)
                generic->defaultValue->visit(this);
    }

    void types(const AstArray<AstType*>& list)
    {
        for (AstType* type : list)
            type->visit(this);
    }

    void typeList(const AstTypeList& list)
    {
        types(list.types);

        if (list.tailType)
            list.tailType->visit(this);
    }

    void typeArguments(const AstArray<AstTypeOrPack>& arguments)
    {
        for (const AstTypeOrPack& argument : arguments)
        {
            if (argument.type)
                argument.type->visit(this);
            else
                argument.typePack->visit(this);
        }
    }

    void typeIndexer(const AstTableIndexer* indexer)
    {
        add(
            NodeKind::TypeIndexer,
            [&]
            {
                indexer->indexType->visit(this);
                indexer->resultType->visit(this);
            }
        );
    }
};

} // namespace

std::vector<Node> collectNodes(AstStatBlock* root, const LineTable& lines)
{
    std::vector<Node> nodes;
    NodeCollector collector(lines, nodes);
    root->visit(&collector);
    return nodes;
}

} // namespace tempr
