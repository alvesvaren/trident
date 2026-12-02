(comment) @comment

(header) @keyword
"group" @keyword
(kind) @keyword
(modifier) @keyword.modifier

(node_declaration name: (name) @type)
(group name: (name) @type)
(relation from: (name) @type)
(relation to: (name) @type)

(arrow) @operator
(visibility) @operator
(separator) @punctuation.delimiter

(member_text) @property

(string) @string
(relation_label) @string

(directive_name) @attribute
(directive value: (identifier) @constant)
(number) @number

["{" "}" "(" ")"] @punctuation.bracket
[":" ","] @punctuation.delimiter
