#include "lines.h"
#include "nodes.h"
#include "scopes.h"
#include "syntax.h"
#include "tree.h"
#include "types.h"

#include "Luau/Common.h"
#include "Luau/Lexer.h"
#include "Luau/ParseOptions.h"
#include "Luau/Parser.h"

#include <cstring>
#include <memory>
#include <mutex>
#include <string>
#include <utility>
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
    std::vector<uint8_t> treeStorage;
    std::vector<std::string> messageStorage;
    std::vector<SyntaxError> errorStorage;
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

void storeErrors(OwnedParsed& parsed, const std::vector<ParseError>& errors)
{
    for (const ParseError& error : errors)
        parsed.messageStorage.push_back(error.getMessage());

    for (size_t index = 0; index < errors.size(); index++)
    {
        const Position& begin = errors[index].getLocation().begin;
        parsed.errorStorage.push_back({begin.line, begin.column, parsed.messageStorage[index].c_str()});
    }

    parsed.errors = parsed.errorStorage.data();
    parsed.errorCount = parsed.errorStorage.size();
}

void storeTree(OwnedParsed& parsed, AstStatBlock* root)
{
    parsed.treeStorage = writeTree(root);
    parsed.tree = parsed.treeStorage.data();
    parsed.treeSize = parsed.treeStorage.size();
}

void storeSyntax(OwnedParsed& parsed, std::vector<Token> tokens, AstStatBlock* root, const LineTable& lines)
{
    parsed.tokenStorage = std::move(tokens);
    parsed.tokens = parsed.tokenStorage.data();
    parsed.tokenCount = parsed.tokenStorage.size();

    parsed.nodeStorage = collectNodes(root, lines);
    parsed.nodes = parsed.nodeStorage.data();
    parsed.nodeCount = parsed.nodeStorage.size();
}

void storeScopes(OwnedParsed& parsed, AstStatBlock* root, const LineTable& lines)
{
    parsed.scopes = collectScopes(root, lines);
    parsed.locals = parsed.scopes.locals.data();
    parsed.localCount = parsed.scopes.locals.size();
    parsed.names = parsed.scopes.names.data();
    parsed.nameCount = parsed.scopes.names.size();

    parsed.typeStorage = collectTypes(root, lines);
    parsed.types = parsed.typeStorage.data();
    parsed.typeCount = parsed.typeStorage.size();
}

std::unique_ptr<OwnedParsed> parse(const char* source, size_t size, Output output)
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
        storeErrors(*parsed, result.errors);
        return parsed;
    }

    if (output == Output::Tree)
    {
        storeTree(*parsed, result.root);
        return parsed;
    }

    LineTable lines(source, size);
    storeSyntax(*parsed, readTokens(source, size, names, lines), result.root, lines);

    if (output == Output::Scopes)
        storeScopes(*parsed, result.root, lines);

    return parsed;
}

} // namespace

// Returns null if parsing threw, since no exception may cross the C boundary.
// Free the result with luau_shim_free.
extern "C" const Parsed* luau_shim_parse(const char* source, size_t size, Output output)
{
    try
    {
        return parse(source, size, output).release();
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
