export const TUTORIAL_NAME = "Tutorial";

export const TUTORIAL = `%% Trident Tutorial
%% Try editing the code, dragging boxes on the canvas, hovering keywords
%% for docs, pressing Ctrl+Space for snippets, or F2 to rename a symbol.

@layout: organic

%% 1. Classes, modifiers, members, separators (---), and inline markup (*italic*, _underline_)
group Shop {
    abstract class *Account* {
        + _id_: string
        # email: string
        ---
        + displayName(): string
    }

    class Customer "Shop Customer" {
        + tier: Tier
        ---
        + placeOrder(): Order
    }

    enum Tier {
        Standard
        Pro
    }

    class Order {
        + number: int
        + total(): number
    }

    struct LineItem {
        + sku: string
        + qty: int
    }
}

%% 2. Interfaces and other kinds (trait, record, object)
interface Payable {
    + charge(amount: number): bool
}

%% 3. Relations: --|> inheritance, ..|> realization, *-- composition,
%%    --> association, ..> dependency, o-- aggregation, --- plain line
Customer --|> Account
Order ..|> Payable
Order *-- LineItem : items
Customer --> Order : places
Customer ..> Tier

%% 4. Shapes & ER notation: rectangle, circle, diamond, triangle, weak, identifying
group ER {
    rectangle User
    circle _UserId_
    diamond Owns
    weak rectangle Session

    User --- UserId
    User --- Owns : 1
    Owns --- Session : N
}

%% 5. Canvas directives: drag or resize any box to write @pos / @width / @height.
%%    Resize just one edge to keep the other axis auto-sized.
`;
