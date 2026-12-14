function escapeHtml(str: string): string {
    return str
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;');
}

type Lang = 'rust' | 'php' | 'go' | 'tsx' | 'vue';

function getPatterns(lang: Lang): { type: string; regex: RegExp }[] {
    if (lang === 'rust') {
        return [
            { type: 'comment', regex: /\/\/[^\n]*|\/\*[\s\S]*?\*\// },
            { type: 'attr', regex: /#!?\[[^\]]+\]/ },
            { type: 'string', regex: /r#*"[\s\S]*?"#*|"(?:\\.|[^"\\])*"/ },
            { type: 'lifetime', regex: /'[a-zA-Z_][a-zA-Z0-9_]*/ },
            {
                type: 'keyword',
                regex: /\b(?:as|async|await|break|const|continue|crate|dyn|else|enum|extern|false|fn|for|if|impl|in|let|loop|match|mod|move|mut|pub|ref|return|self|Self|static|struct|super|trait|true|type|unsafe|use|where|while)\b/,
            },
            { type: 'macro', regex: /\b[a-z_][a-z0-9_]*!/ },
            { type: 'type', regex: /\b[A-Z][A-Za-z0-9_]*\b/ },
            { type: 'number', regex: /\b\d+(?:\.\d+)?(?:_[a-zA-Z0-9]+)?\b/ },
            { type: 'fn', regex: /\b[a-z_][a-z0-9_]*(?=\s*(?:::<[^>]+>)?\s*\()/ },
        ];
    }

    if (lang === 'php') {
        return [
            { type: 'comment', regex: /\/\/[^\n]*|\/\*[\s\S]*?\*\// },
            { type: 'string', regex: /'(?:\\.|[^'\\])*'|"(?:\\.|[^"\\])*"/ },
            { type: 'attr', regex: /\$[a-zA-Z_][a-zA-Z0-9_]*/ },
            {
                type: 'keyword',
                regex: /\b(?:class|extends|implements|public|protected|private|static|function|return|use|namespace|new|true|false|null|array|string|int|bool|void)\b/,
            },
            { type: 'type', regex: /\b[A-Z][A-Za-z0-9_]*\b/ },
            { type: 'number', regex: /\b\d+(?:\.\d+)?\b/ },
            { type: 'fn', regex: /\b[a-z_][a-zA-Z0-9_]*(?=\s*\()/ },
        ];
    }

    if (lang === 'go') {
        return [
            { type: 'comment', regex: /\/\/[^\n]*|\/\*[\s\S]*?\*\// },
            { type: 'string', regex: /`[^`]*`|"(?:\\.|[^"\\])*"/ },
            {
                type: 'keyword',
                regex: /\b(?:package|import|func|type|struct|interface|return|var|const|if|else|for|range|true|false|nil|string|int|bool|float64)\b/,
            },
            { type: 'type', regex: /\b[A-Z][A-Za-z0-9_]*\b/ },
            { type: 'number', regex: /\b\d+(?:\.\d+)?\b/ },
            { type: 'fn', regex: /\b[a-zA-Z_][a-zA-Z0-9_]*(?=\s*\()/ },
        ];
    }

    // tsx / vue
    return [
        { type: 'comment', regex: /\/\/[^\n]*|\/\*[\s\S]*?\*\/|<!--[\s\S]*?-->/ },
        { type: 'string', regex: /`(?:\\.|[^`\\])*`|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'/ },
        {
            type: 'keyword',
            regex: /\b(?:import|export|default|from|const|let|function|return|type|interface|as|async|await|true|false|null|undefined|setup|lang)\b/,
        },
        { type: 'attr', regex: /<\/?[a-zA-Z0-9_-]+/ },
        { type: 'type', regex: /\b[A-Z][A-Za-z0-9_]*\b/ },
        { type: 'number', regex: /\b\d+(?:\.\d+)?\b/ },
        { type: 'fn', regex: /\b[a-z_$][a-zA-Z0-9_$]*(?=\s*\()/ },
    ];
}

export function highlightCode(code: string, lang: Lang): string {
    const patterns = getPatterns(lang);
    const combined = new RegExp(patterns.map((p) => `(${p.regex.source})`).join('|'), 'gm');

    let out = '';
    let lastIndex = 0;
    let match: RegExpExecArray | null;

    while ((match = combined.exec(code)) !== null) {
        if (match.index > lastIndex) {
            out += escapeHtml(code.slice(lastIndex, match.index));
        }
        let matchedType: string | null = null;
        for (let i = 0; i < patterns.length; i++) {
            if (match[i + 1] !== undefined) {
                matchedType = patterns[i].type;
                break;
            }
        }
        const text = escapeHtml(match[0]);
        out += matchedType ? `<span class="tok-${matchedType}">${text}</span>` : text;
        lastIndex = combined.lastIndex;
    }

    if (lastIndex < code.length) {
        out += escapeHtml(code.slice(lastIndex));
    }

    return out;
}

export function highlightRust(code: string): string {
    return highlightCode(code, 'rust');
}
