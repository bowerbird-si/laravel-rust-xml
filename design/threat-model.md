# XML trust boundaries

Incoming documents and fragments are untrusted. Reject document type declarations before interpreting any entity. Decode only character references and the five predefined XML names. Never open a URI. Resolve relative references as strings.

Bound the source bytes, element depth, nodes, attributes, namespace declarations and expanded names. Charge each repeated namespace URI before materializing a Clark name. Use indexed bindings with scoped restoration and sets for duplicate attributes. Reject excess work with an error visible to the caller. Validate the entire document before calling application code.

Application callbacks and namespace configuration are trusted. They can allocate memory or perform I/O. Applications must set transport deadlines, authorize destinations and validate domain data separately. Raw fragments go back through the parser before serialization.
