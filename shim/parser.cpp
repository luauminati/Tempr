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
    Statement,
    Body,
    DoBlock,
    Assignment,
    Unary,
    Binary,
    Method,
    Conditional,
    Condition,
    Consequence,
    Alternative,
};

struct Node
{
    NodeKind kind;
    uint32_t start;
    uint32_t end;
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

    void statements(AstStatBlock* block)
    {
        for (AstStat* statement : block->body)
        {
            add(NodeKind::Statement, statement->location);

            if (auto nested = statement->as<AstStatBlock>())
            {
                add(NodeKind::DoBlock, nested->location);
                statements(nested);
            }
            else
            {
                statement->visit(this);
            }
        }
    }

    bool visit(AstStatBlock* block) override
    {
        add(NodeKind::Body, block->location);
        statements(block);
        return false;
    }

    bool visit(AstStatLocal* node) override
    {
        if (node->values.size > 0)
            add(NodeKind::Assignment, node->values.data[0]->location);
        return true;
    }

    bool visit(AstStatAssign* node) override
    {
        add(NodeKind::Assignment, node->values.data[0]->location);
        return true;
    }

    bool visit(AstStatCompoundAssign* node) override
    {
        add(NodeKind::Assignment, node->value->location);
        return true;
    }

    bool visit(AstExprUnary* node) override
    {
        add(NodeKind::Unary, node->location);
        return true;
    }

    bool visit(AstExprBinary* node) override
    {
        add(NodeKind::Binary, Location(node->left->location.end, node->right->location.begin));
        return true;
    }

    bool visit(AstExprIndexName* node) override
    {
        if (node->op == ':')
            add(NodeKind::Method, Location(node->opPosition, 1));
        return true;
    }

    bool visit(AstExprIfElse* node) override
    {
        add(NodeKind::Conditional, node->location);
        add(NodeKind::Condition, node->condition->location);
        add(NodeKind::Consequence, node->trueExpr->location);
        add(NodeKind::Alternative, node->falseExpr->location);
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

private:
    const LineTable& lines;
    std::vector<Node>& nodes;

    void add(NodeKind kind, const Location& location)
    {
        nodes.push_back({kind, lines.offset(location.begin), lines.offset(location.end)});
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

    NodeCollector(lines, parsed->nodeStorage).statements(result.root);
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
