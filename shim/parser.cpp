#include "Luau/Ast.h"
#include "Luau/Common.h"
#include "Luau/Lexer.h"
#include "Luau/ParseOptions.h"
#include "Luau/Parser.h"

#include <cstdint>
#include <cstring>
#include <memory>
#include <mutex>
#include <string>
#include <type_traits>
#include <utility>
#include <vector>

using namespace Luau;

namespace
{

enum class TokenKind : uint32_t
{
    Code,
    LineComment,
    BlockComment,
};

struct Token
{
    TokenKind kind;
    uint32_t start;
    uint32_t end;
};

enum class NodeKind : uint32_t
{
    Block,
    Do,
    If,
    While,
    Repeat,
    NumericFor,
    GenericFor,
    Return,
    Jump,
    Local,
    Assignment,
    CallStatement,
    FunctionStatement,
    TypeAlias,
    TypeFunction,

    Atom,
    Group,
    RedundantGroup,
    Field,
    Method,
    Index,
    Call,
    Instantiate,
    Function,
    Table,
    NamedItem,
    KeyedItem,
    Unary,
    Binary,
    Cast,
    Conditional,
    InterpolatedString,

    TypeReference,
    TypeSingleton,
    TypeTable,
    TypeArray,
    TypeProperty,
    TypeIndexer,
    TypeCallback,
    Typeof,
    Union,
    Intersection,
    Optional,
    TypeGroup,
    TypePack,
    BareTypePack,
    VariadicPack,
    GenericPack,

    Verbatim,
};

struct Node
{
    NodeKind kind;
    uint32_t end;

    uint32_t depth;

    int32_t value;
};

struct Parsed
{
    const Token* tokens = nullptr;
    size_t tokenCount = 0;
    const Node* nodes = nullptr;
    size_t nodeCount = 0;

    const char* error = nullptr;
    uint32_t errorLine = 0;
    uint32_t errorColumn = 0;
};

struct OwnedParsed : Parsed
{
    std::vector<Token> tokenStorage;
    std::vector<Node> nodeStorage;
    std::string errorStorage;
};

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

    uint32_t offset(Position position) const
    {
        return starts[position.line] + position.column;
    }

private:
    std::vector<uint32_t> starts{0};
};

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
                    if (statement->is<AstStatBlock>())
                        add(NodeKind::Do, statement);
                    else
                        statement->visit(this);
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
                expressions(node->values);
                node->body->visit(this);
            }
        );
        return false;
    }

    bool visit(AstStatReturn* node) override
    {
        add(NodeKind::Return, [&] { expressions(node->list); });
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
                expressions(node->values);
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
                expressions(node->values);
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
                for (AstGenericType* generic : node->generics)
                    if (generic->defaultValue)
                        generic->defaultValue->visit(this);

                for (AstGenericTypePack* generic : node->genericPacks)
                    if (generic->defaultValue)
                        generic->defaultValue->visit(this);

                node->type->visit(this);
            }
        );
        return false;
    }

    bool visit(AstStatTypeFunction* node) override
    {
        add(NodeKind::TypeFunction, node->body);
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
        return leaf(NodeKind::Atom, hash(node->value));
    }

    bool visit(AstExprGroup* node) override
    {
        add(isSelfContained(node->expr) ? NodeKind::RedundantGroup : NodeKind::Group, node->expr);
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

    // AstVisitor skips the type arguments of a method.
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

                expressions(node->args);
            }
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
            }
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
    uint32_t depth = 0;

    template<typename Children>
    void add(NodeKind kind, const Children& children, int32_t value = 0)
    {
        size_t index = nodes.size();
        bool isCounted = kind != NodeKind::RedundantGroup;
        nodes.push_back({kind, 0, depth, value});
        depth += isCounted;

        if constexpr (std::is_invocable_v<Children>)
            children();
        else
            children->visit(this);

        depth -= isCounted;
        nodes[index].end = uint32_t(nodes.size());
    }

    bool leaf(NodeKind kind, int32_t value = 0)
    {
        add(kind, [] {}, value);
        return false;
    }

    bool verbatim(AstNode* node)
    {
        return leaf(NodeKind::Verbatim, int32_t(lines.offset(node->location.end)));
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

    void operand(AstExpr* expression)
    {
        if (AstExprGroup* group = expression->as<AstExprGroup>())
            add(NodeKind::Group, group->expr);
        else
            expression->visit(this);
    }

    // Parentheses around a unary operator matter next to a power, and around
    // a negative number they are easier to read in arithmetic: a - (-1).
    void binaryOperand(AstExpr* expression, AstExprBinary::Op op)
    {
        bool isPower = op == AstExprBinary::Op::Pow;
        bool isArithmetic = op < AstExprBinary::Op::CompareNe;

        if ((isArithmetic && isGroupedUnary(expression, AstExprUnary::Op::Minus)) ||
            (isPower && (isGroupedUnary(expression, AstExprUnary::Op::Not) || isGroupedUnary(expression, AstExprUnary::Op::Len))))
            operand(expression);
        else
            expression->visit(this);
    }

    void condition(AstExpr* expression)
    {
        AstExprGroup* group = expression->as<AstExprGroup>();

        if (group && !group->expr->is<AstExprIfElse>())
            add(NodeKind::RedundantGroup, [&] { condition(group->expr); });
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

    static bool isGroupedNumber(AstExpr* expression)
    {
        return isGroupedUnary(expression, AstExprUnary::Op::Minus) ||
               (expression->is<AstExprGroup>() && ungrouped(expression)->is<AstExprConstantInteger>());
    }

    static AstExpr* ungrouped(AstExpr* expression)
    {
        while (AstExprGroup* group = expression->as<AstExprGroup>())
            expression = group->expr;

        return expression;
    }

    static bool isGroupedUnary(AstExpr* expression, AstExprUnary::Op op)
    {
        if (!expression->is<AstExprGroup>())
            return false;

        AstExprUnary* unary = ungrouped(expression)->as<AstExprUnary>();
        return unary && unary->op == op;
    }

    static bool isSelfContained(AstExpr* expression)
    {
        return expression->is<AstExprGroup>() || expression->is<AstExprConstantNil>() || expression->is<AstExprConstantBool>() ||
               expression->is<AstExprConstantNumber>() || expression->is<AstExprConstantInteger>() || expression->is<AstExprConstantString>() ||
               expression->is<AstExprInterpString>() || expression->is<AstExprLocal>() || expression->is<AstExprGlobal>() ||
               expression->is<AstExprIndexName>() || expression->is<AstExprIndexExpr>() || expression->is<AstExprFunction>() ||
               expression->is<AstExprTable>() || expression->is<AstExprUnary>();
    }

    static int32_t precedence(AstExprBinary::Op op)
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
        case AstExprBinary::Op::Pow:
            return -7;
        default:
            return 3;
        }
    }

    static int32_t hash(const AstArray<char>& text)
    {
        uint32_t result = 2166136261;

        for (char character : text)
            result = (result ^ uint8_t(character)) * 16777619;

        return int32_t(result);
    }
};

void enableLuauFlags()
{
    static std::once_flag once;
    std::call_once(
        once,
        []
        {
            for (FValue<bool>* flag = FValue<bool>::list; flag; flag = flag->next)
                if (strncmp(flag->name, "Luau", 4) == 0)
                    flag->value = true;
        }
    );
}

TokenKind tokenKind(Lexeme::Type type)
{
    switch (type)
    {
    case Lexeme::Comment:
        return TokenKind::LineComment;
    case Lexeme::BlockComment:
        return TokenKind::BlockComment;
    default:
        return TokenKind::Code;
    }
}

void readTokens(const char* source, size_t size, AstNameTable& names, const LineTable& lines, std::vector<Token>& tokens)
{
    Lexer lexer(source, size, names);
    lexer.setReadNames(false);

    while (lexer.next().type != Lexeme::Eof)
    {
        const Lexeme& lexeme = lexer.current();
        tokens.push_back({tokenKind(lexeme.type), lines.offset(lexeme.location.begin), lexer.getOffset()});
    }
}

std::unique_ptr<OwnedParsed> parse(const char* source, size_t size)
{
    enableLuauFlags();

    Allocator allocator;
    AstNameTable names(allocator);
    ParseOptions options;
    options.allowDeclarationSyntax = true;

    ParseResult result = Parser::parse(source, size, names, allocator, options);
    auto parsed = std::make_unique<OwnedParsed>();

    if (!result.errors.empty())
    {
        const ParseError& error = result.errors.front();
        parsed->errorStorage = error.getMessage();
        parsed->error = parsed->errorStorage.c_str();
        parsed->errorLine = error.getLocation().begin.line;
        parsed->errorColumn = error.getLocation().begin.column;
        return parsed;
    }

    LineTable lines(source, size);
    readTokens(source, size, names, lines, parsed->tokenStorage);
    parsed->tokens = parsed->tokenStorage.data();
    parsed->tokenCount = parsed->tokenStorage.size();

    NodeCollector collector(lines, parsed->nodeStorage);
    result.root->visit(&collector);
    parsed->nodes = parsed->nodeStorage.data();
    parsed->nodeCount = parsed->nodeStorage.size();

    return parsed;
}

} // namespace

extern "C" const Parsed* tempr_parse(const char* source, size_t size)
{
    try
    {
        return parse(source, size).release();
    }
    catch (...)
    {
        return nullptr;
    }
}

extern "C" void tempr_free(const Parsed* parsed)
{
    delete static_cast<const OwnedParsed*>(parsed);
}
