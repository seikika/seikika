#!/usr/bin/env python3
"""Write one Backstage catalog that both portals read: python3 catalog.py OUT

Three repositories of catalog-info.yaml files. `org` holds teams and people, `shop` holds the
software, with OpenAPI definitions and TechDocs folders, and `broken` holds an entity that refers to
things that do not exist, because real catalogs have some. The output is the same on every run.
"""
import json
import sys
from pathlib import Path

DOMAINS = {
    "commerce": ("Commerce", "payments", "Everything between a full basket and a paid order."),
    "logistics": ("Logistics", "fulfilment", "Stock, warehouses and deliveries."),
    "experience": ("Customer experience", "storefront", "What a shopper sees and touches."),
    "foundation": ("Foundation", "platform", "Shared infrastructure and tools for every team."),
}
TEAMS = {  # name: title, parent, what it does, people
    "engineering": ("Engineering", None, "All engineering teams.", []),
    "product-engineering": ("Product engineering", "engineering", "Teams that build the shop.", []),
    "payments": ("Payments", "product-engineering", "Takes, refunds and reconciles payments.",
                 ["Ada Okafor", "Marek Nowak", "Lucia Ferreira", "Tom Ashby"]),
    "checkout": ("Checkout", "product-engineering", "Basket, pricing and order placement.",
                 ["Priya Raman", "Jonas Lind", "Hana Sato"]),
    "storefront": ("Storefront", "product-engineering", "Web shop, search and product pages.",
                   ["Noor Haddad", "Ben Carter", "Elise Dubois", "Kofi Mensah"]),
    "fulfilment": ("Fulfilment", "product-engineering", "Picks, packs and ships orders.",
                   ["Ines Duarte", "Oskar Berg", "Mei Lin"]),
    "platform": ("Platform", "engineering", "Runs clusters, pipelines and this portal.",
                 ["Grace Muller", "Dev Patel", "Yuki Tanaka", "Sam Reyes"]),
    "data": ("Data", "engineering", "Warehouse, events and reporting.",
             ["Lena Fischer", "Omar Aziz", "Ruth Klein"]),
}
# name, type, lifecycle, owner, system, description, tags, provides, consumes, depends on
S, W, L = "service", "website", "library"
COMPONENTS = [
    ("payments-api", S, "production", "payments", "payments", "Takes card and wallet payments.", "java", ["payments"], ["ledger", "customers"], ["component:payment-gateway", "resource:payments-db"]),
    ("payment-gateway", S, "production", "payments", "payments", "Talks to the card networks and banks.", "java", [], [], ["resource:payments-events"]),
    ("payments-worker", S, "production", "payments", "payments", "Settles payments in the background.", "java", [], ["payments"], ["resource:payments-db", "resource:payments-events"]),
    ("refunds", S, "production", "payments", "payments", "Issues full and partial refunds.", "go", ["refunds"], ["payments"], ["component:payments-api"]),
    ("ledger", S, "production", "payments", "payments", "Double-entry record of all money movements.", "go", ["ledger"], [], ["resource:ledger-db"]),
    ("fraud-check", S, "experimental", "payments", "payments", "Scores each payment for fraud risk.", "python", ["fraud"], [], ["resource:warehouse"]),
    ("payments-sdk", L, "production", "payments", "payments", "Client library for the payments API.", "typescript", [], ["payments"], []),
    ("invoice-pdf", S, "deprecated", "payments", "payments", "Old PDF invoices, replaced by documents.", "java", [], ["ledger"], []),
    ("basket", S, "production", "checkout", "checkout", "Keeps what a shopper intends to buy.", "go", ["basket"], ["catalogue", "pricing"], ["resource:basket-cache"]),
    ("pricing", S, "production", "checkout", "checkout", "Works out prices, tax and discounts.", "java", ["pricing"], ["catalogue"], ["resource:pricing-db"]),
    ("order-placement", S, "production", "checkout", "checkout", "Turns a basket into an order.", "java", ["orders"], ["basket", "payments", "stock"], ["component:payments-api", "resource:orders-db"]),
    ("checkout-web", W, "production", "checkout", "checkout", "The checkout pages.", "typescript", [], ["basket", "orders", "payments"], ["component:design-system"]),
    ("vouchers", S, "experimental", "checkout", "checkout", "Gift cards and discount codes.", "go", ["vouchers"], ["pricing"], []),
    ("web-shop", W, "production", "storefront", "shop", "The public web shop.", "typescript", [], ["catalogue", "search", "basket", "customers"], ["component:design-system", "resource:cdn"]),
    ("shop-ios", "mobile-app", "production", "storefront", "shop", "The iOS app.", "swift", [], ["catalogue", "search", "basket", "orders"], []),
    ("shop-android", "mobile-app", "production", "storefront", "shop", "The Android app.", "kotlin", [], ["catalogue", "search", "basket", "orders"], []),
    ("product-catalogue", S, "production", "storefront", "shop", "Products, categories and images.", "java", ["catalogue"], [], ["resource:catalogue-db"]),
    ("product-search", S, "production", "storefront", "shop", "Search and suggestions.", "python", ["search"], ["catalogue"], ["resource:search-index"]),
    ("customer-accounts", S, "production", "storefront", "shop", "Sign-up, profiles and addresses.", "go", ["customers"], [], ["resource:customers-db"]),
    ("recommendations", S, "experimental", "storefront", "shop", "Suggests products to a shopper.", "python", ["recommendations"], ["catalogue"], ["resource:warehouse"]),
    ("design-system", L, "production", "storefront", "shop", "Shared web components and styles.", "typescript", [], [], []),
    ("stock", S, "production", "fulfilment", "warehouse", "How many of each product are where.", "java", ["stock"], ["catalogue"], ["resource:stock-db"]),
    ("shipping", S, "production", "fulfilment", "delivery", "Books carriers and prints labels.", "go", ["shipping"], ["orders", "stock"], ["resource:shipping-events"]),
    ("tracking", S, "production", "fulfilment", "delivery", "Where a parcel is right now.", "go", ["tracking"], ["shipping"], []),
    ("returns", S, "production", "fulfilment", "delivery", "Accepts returned parcels.", "java", ["returns"], ["orders", "refunds"], ["component:refunds"]),
    ("warehouse-app", W, "production", "fulfilment", "warehouse", "Tablet app for warehouse staff.", "typescript", [], ["stock", "shipping"], ["component:design-system"]),
    ("developer-portal", W, "production", "platform", "developer-tools", "This portal.", "rust", [], [], []),
    ("deploy-tool", S, "production", "platform", "developer-tools", "Ships builds to the clusters.", "go", ["deployments"], [], ["resource:main-cluster"]),
    ("feature-flags", S, "production", "platform", "developer-tools", "Turns features on for some shoppers.", "go", ["flags"], [], ["resource:flags-db"]),
    ("identity", S, "production", "platform", "access", "Signs staff and services in.", "go", ["identity"], [], ["resource:main-cluster"]),
    ("event-pipeline", S, "production", "data", "insights", "Moves events into the warehouse.", "scala", ["events"], [], ["resource:payments-events", "resource:warehouse"]),
    ("sales-reports", W, "production", "data", "insights", "Daily and weekly sales figures.", "python", [], ["events"], ["resource:warehouse"]),
]
SYSTEMS = {"payments": ("payments", "commerce"), "checkout": ("checkout", "commerce"),
           "shop": ("storefront", "experience"), "warehouse": ("fulfilment", "logistics"),
           "delivery": ("fulfilment", "logistics"), "developer-tools": ("platform", "foundation"),
           "access": ("platform", "foundation"), "insights": ("data", "foundation")}
RESOURCES = [("payments-db", "database", "payments", "payments"), ("ledger-db", "database", "payments", "payments"),
             ("payments-events", "queue", "payments", "payments"), ("basket-cache", "cache", "checkout", "checkout"),
             ("pricing-db", "database", "checkout", "checkout"), ("orders-db", "database", "checkout", "checkout"),
             ("cdn", "cdn", "storefront", "shop"), ("catalogue-db", "database", "storefront", "shop"),
             ("search-index", "search-index", "storefront", "shop"), ("customers-db", "database", "storefront", "shop"),
             ("stock-db", "database", "fulfilment", "warehouse"), ("shipping-events", "queue", "fulfilment", "delivery"),
             ("main-cluster", "kubernetes-cluster", "platform", "developer-tools"), ("flags-db", "database", "platform", "developer-tools"),
             ("warehouse", "data-warehouse", "data", "insights")]
DOCS = {"payments-api", "order-placement", "web-shop", "product-search", "shipping", "deploy-tool"}


def title(name):
    return name.replace("-", " ").capitalize().replace("api", "API").replace("sdk", "SDK").replace("Shop ios", "Shop for iOS")


def entity(kind, name, spec, **metadata):
    return {"apiVersion": "backstage.io/v1alpha1", "kind": kind, "metadata": {"name": name, **metadata}, "spec": spec}


def openapi(api, what):
    noun = api.rstrip("s")
    ref = {"$ref": f"#/components/schemas/{noun.capitalize()}"}
    body = {"content": {"application/json": {"schema": ref}}}
    ident = {"name": "id", "in": "path", "required": True, "description": f"The {noun}'s ID.", "schema": {"type": "string", "format": "uuid"}}
    return {"openapi": "3.0.3", "info": {"title": title(api), "version": "1.4.0", "description": what}, "paths": {
        f"/{api}": {
            "get": {"operationId": f"list-{api}", "summary": f"List {api}", "tags": [api], "parameters": [
                {"name": "limit", "in": "query", "description": "How many to return, up to 100.", "schema": {"type": "integer", "default": 20, "maximum": 100}},
                {"name": "after", "in": "query", "description": "Continue after this ID.", "schema": {"type": "string"}}],
                "responses": {"200": {"description": "One page.", "content": {"application/json": {"schema": {"type": "array", "items": ref}}}}}},
            "post": {"operationId": f"create-{noun}", "summary": f"Create a {noun}", "tags": [api], "requestBody": {"required": True, **body},
                     "responses": {"201": {"description": "It was created.", **body}, "422": {"description": "A value is missing or not allowed."}}}},
        f"/{api}/{{id}}": {"get": {"operationId": f"get-{noun}", "summary": f"Read one {noun}", "tags": [api], "parameters": [ident],
                                   "responses": {"200": {"description": "The record.", **body}, "404": {"description": "There is no such record."}}}}},
        "components": {"schemas": {noun.capitalize(): {"type": "object", "required": ["id", "status"], "properties": {
            "id": {"type": "string", "format": "uuid"}, "status": {"type": "string", "enum": ["pending", "done", "failed"]},
            "amount": {"type": "integer", "description": "In the smallest unit of the currency."}, "createdAt": {"type": "string", "format": "date-time"}}}}}}


def docs(name, what, owner):
    return {
        "mkdocs.yml": f"site_name: {title(name)}\nnav:\n  - Overview: index.md\n  - Run it locally: local.md\n  - On call: on-call.md\nplugins: [techdocs-core]\n",
        "docs/index.md": f"# {title(name)}\n\n{what} The {owner} team owns it.\n\n## How it works\n\nRequests arrive over HTTP and are checked before any work starts.\n\n| Part | Job |\n|---|---|\n| `api` | Accepts and checks requests |\n| `worker` | Does the slow work |\n\n## Limits\n\nA client can send 200 requests a second. After that it gets status 429 and should wait.\n",
        "docs/local.md": f"# Run it locally\n\nYou need Docker and the company VPN.\n\n1. Clone the repository.\n2. Start its dependencies.\n3. Start the service.\n\n```sh\nmake dependencies\nmake run\ncurl localhost:8080/health\n```\n\n!!! note\n    The first start downloads about 400 MB.\n",
        "docs/on-call.md": f"# On call\n\n## The error rate is high\n\nOpen the dashboard and look for one failing dependency. If a release went out in the last hour, roll it back first.\n\n## The queue keeps growing\n\nAdd workers with `deploy scale {name} --workers 8`, then find out why it is slow.\n",
    }


def main(out):
    files = {}
    org = [entity("Group", n, {"type": "team" if people else "department", "profile": {"displayName": t, "email": f"{n}@acme.example"},
                               **({"parent": parent} if parent else {}), "children": [c for c, v in TEAMS.items() if v[1] == n]}, title=t, description=what)
           for n, (t, parent, what, people) in TEAMS.items()]
    for team, (_, _, _, people) in TEAMS.items():
        for person in people:
            login = person.split()[0].lower()
            org.append(entity("User", login, {"profile": {"displayName": person, "email": f"{login}@acme.example"}, "memberOf": [team]}))
    files["org/catalog-info.yaml"] = org
    shop = [entity("Domain", n, {"owner": f"group:{o}"}, title=t, description=d) for n, (t, o, d) in DOMAINS.items()]
    shop += [entity("System", n, {"owner": f"group:{o}", "domain": d}, title=title(n)) for n, (o, d) in SYSTEMS.items()]
    shop += [entity("Resource", n, {"type": t, "owner": f"group:{o}", "system": s}, title=title(n)) for n, t, o, s in RESOURCES]
    for name, kind, lifecycle, owner, system, what, tag, provides, consumes, depends in COMPONENTS:
        annotations = {"github.com/project-slug": f"acme/{name}"}
        if name in DOCS:
            annotations["backstage.io/techdocs-ref"] = f"dir:./{name}"
            for path, text in docs(name, what, owner).items():
                files[f"shop/{name}/{path}"] = text
        shop.append(entity("Component", name, {"type": kind, "lifecycle": lifecycle, "owner": f"group:{owner}", "system": system,
                                               "providesApis": provides, "consumesApis": consumes, "dependsOn": depends},
                           title=title(name), description=what, tags=[tag], annotations=annotations,
                           links=[{"url": f"https://github.com/acme/{name}", "title": "Source", "icon": "github"},
                                  {"url": f"https://grafana.acme.example/d/{name}", "title": "Dashboard", "icon": "dashboard"},
                                  {"url": f"https://runbooks.acme.example/{name}", "title": "Runbook", "icon": "docs"}]))
        for api in provides:
            shop.append(entity("API", api, {"type": "openapi", "lifecycle": lifecycle, "owner": f"group:{owner}", "system": system,
                                            "definition": json.dumps(openapi(api, what), indent=2)}, title=f"{title(api)} API", description=what))
    files["shop/catalog-info.yaml"] = shop
    files["broken/catalog-info.yaml"] = [entity("Component", "legacy-importer", {
        "type": "service", "lifecycle": "deprecated", "owner": "group:migration", "system": "insights",
        "dependsOn": ["resource:old-mainframe"]}, title="Legacy importer", description="Its team and its database are gone.")]
    for path, content in files.items():
        target = Path(out) / path
        target.parent.mkdir(parents=True, exist_ok=True)
        if not isinstance(content, str):  # JSON is YAML, so both products read it as it is
            content = "\n---\n".join(json.dumps(e, indent=2) for e in content) + "\n"
        target.write_text(content)
    entities = sum(len(c) for c in files.values() if not isinstance(c, str))
    print(f"{entities} entities in {out}")


if __name__ == "__main__":
    main(sys.argv[1])
