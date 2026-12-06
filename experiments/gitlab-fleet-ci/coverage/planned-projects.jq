# Read this fixture's explicit OSCAL inventory-item selections.
.["assessment-plan"] as $plan
| INDEX($plan["local-definitions"]["inventory-items"][]; .uuid) as $items
| [$plan["assessment-subjects"][]
   | if .type != "inventory-item" or has("exclude-subjects") or has("include-all")
     then error("expected an explicit inventory-item selection") else . end
   | .["include-subjects"][]["subject-uuid"] as $uuid
   | [$items[$uuid].props[] | select(.ns == "https://seikika.com/ns/gitlab-fleet" and .name == "project-id") | .value]
   | if length == 1 then first else error("unresolved or ambiguous GitLab project") end]
| sort
