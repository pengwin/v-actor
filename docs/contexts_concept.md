# Idea behind Contexts

Important entity in the `v-actor` should have handle. Handle has the same lifetime as the entity it handles. For example, `ActorHandle` has the same lifetime as the `Actor` it handles. There is can be only one handle for an instance of an entity. Context can be created from the handle, and the context has the same lifetime as the handle. Context can be cloned, and there can be multiple contexts created from the same handle. When handle is dropped, all contexts created from the handle become invalid. Context holds weak reference to the handle, so it does not prevent the handle from being dropped.

# RuntimeContext

`RuntimeContext` is a context that holds the reference to the runtime instance. It can be created from `RuntimeHandle`. It can be cloned, and there can be multiple `RuntimeContext`s created from the same `RuntimeHandle`. When handle is dropped, all `RuntimeHandle`s created from the handle become invalid, and any operation which uses cancellation token of this context should be cancelled.

# RequestContext

`RequestContext` is a context that holds the reference to the request. When request canceled, request context becomes invalid and cancellation token related to the request should be cancelled.

# MessageContext

`Message` + `RequestContext` = `MessageContext`.

# ActorContext

