#include "lines.h"
#include "nodes.h"
#include "scopes.h"
#include "syntax.h"
#include "types.h"

#include "Luau/Common.h"
#include "Luau/Lexer.h"
#include "Luau/ParseOptions.h"
#include "Luau/Parser.h"

#include <cstring>
#include <memory>
#include <mutex>
#include <string>
#include <vector>

using namespace Luau;
using namespace shim;

namespace
{

struct OwnedParsed : Parsed
{
    std::vector<Token> tokenStorage;
    std::vector<Node> nodeStorage;
    Scopes scopes;
    std::vector<TypeSpan> typeStorage;
    std::string errorStorage;
};

void enableLuauFlags()
{
    static std::once_flag once;
    std::call_once(
        once,
        []
        {
            for (FValue<bool>* flag = FValue<bool>::list; flag; flag = flag->next)
                if (strncmp(flag->name, "Luau", 4) == 0 || strcmp(flag->name, "DebugLuauUserDefinedClasses") == 0)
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

std::vector<Token> readTokens(const char* source, size_t size, AstNameTable& names, const LineTable& lines)
{
    std::vector<Token> tokens;
    Lexer lexer(source, size, names);
    lexer.setReadNames(false);

    while (lexer.next().type != Lexeme::Eof)
    {
        const Lexeme& lexeme = lexer.current();
        tokens.push_back({tokenKind(lexeme.type), lines.offset(lexeme.location.begin), lexer.getOffset()});
    }

    return tokens;
}

std::unique_ptr<OwnedParsed> parse(const char* source, size_t size, bool hasScopes)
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

    parsed->tokenStorage = readTokens(source, size, names, lines);
    parsed->tokens = parsed->tokenStorage.data();
    parsed->tokenCount = parsed->tokenStorage.size();

    parsed->nodeStorage = collectNodes(result.root, lines);
    parsed->nodes = parsed->nodeStorage.data();
    parsed->nodeCount = parsed->nodeStorage.size();

    if (hasScopes)
    {
        parsed->scopes = collectScopes(result.root, lines);
        parsed->locals = parsed->scopes.locals.data();
        parsed->localCount = parsed->scopes.locals.size();
        parsed->names = parsed->scopes.names.data();
        parsed->nameCount = parsed->scopes.names.size();

        parsed->typeStorage = collectTypes(result.root, lines);
        parsed->types = parsed->typeStorage.data();
        parsed->typeCount = parsed->typeStorage.size();
    }

    return parsed;
}

} // namespace

// Returns null if parsing threw, since no exception may cross the C boundary.
// Free the result with luau_shim_free.
extern "C" const Parsed* luau_shim_parse(const char* source, size_t size, bool hasScopes)
{
    try
    {
        return parse(source, size, hasScopes).release();
    }
    catch (...)
    {
        return nullptr;
    }
}

extern "C" void luau_shim_free(const Parsed* parsed)
{
    delete static_cast<const OwnedParsed*>(parsed);
}
