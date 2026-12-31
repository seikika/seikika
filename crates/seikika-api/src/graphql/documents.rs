//! REST selects the legacy response shape using aliases. Portal operations
//! select only the fields their components render.

pub(crate) const ME: &str = "{ result: me }";
pub(crate) const SNAPSHOT: &str = "{ result: snapshotInfo }";
pub(crate) const ENTITY: &str = "query($id:String!, $fields:String) {
    result: entity(id:$id) { id kind fields(select:$fields) provenance inbound outbound snapshot caller }
}";
pub(crate) const ENTITY_VIEW: &str = "query($id:String!) { result: entityView(id:$id) }";
pub(crate) const ENTITY_SCORES: &str =
    "query($id:String!) { result: entity(id:$id) { entity:id snapshot scorecards } }";
pub(crate) const ENTITY_TOOLS: &str = "query($id:String!) {
    result: entity(id:$id) {
        snapshot refreshable restricted assigned
        actions { name description allowed permission }
        freshness { connector kind last_read:lastRead problem }
    }
}";
pub(crate) const ENTITY_PAGE: &str = "query($id:String!) {
    result: entity(id:$id) {
        snapshot entity:record scorecards fixes relations viewer refreshable
        actions { name description permission allowed }
        freshness { connector kind last_read:lastRead problem }
    }
}";
pub(crate) const GRAPH: &str = "query($id:String!, $relation:String, $direction:String, $depth:Int) {
    result: graph(id:$id, relation:$relation, direction:$direction, depth:$depth) { snapshot root nodes { id kind title } edges { from relation to } }
}";
pub(crate) const EXPLAIN: &str = "query($id:String!, $field:String, $rule:String) {
    result: explain(id:$id, field:$field, rule:$rule)
}";

pub(super) fn portal(name: Option<&str>) -> Option<&'static str> {
    Some(match name? {
        "EntityTools" => {
            "query EntityTools($id:String!, $rated:Boolean! = true) {
            entity(id:$id) {
                snapshot refreshable restricted assigned @include(if:$rated)
                actions { name description allowed permission }
                freshness { connector kind last_read:lastRead problem }
            }
        }"
        }
        "PortalUnread" => "query PortalUnread { unread }",
        "PortalHome" => "query PortalHome { home { snapshot teams owned read_at:readAt } }",
        "PortalOperations" => "query PortalOperations { operations }",
        "PortalStatus" => {
            "query PortalStatus { portalStatus { snapshot admin audit reading unreadable hasAssignedStandards } }"
        }
        "Ownership" => "query Ownership($id:String!) { explain(id:$id,field:\"ownership\") }",
        "EntityHistory" => "query EntityHistory($id:String!) {entityHistory(id:$id,options:{})}",
        "ScorecardHistory" => {
            "query ScorecardHistory($id:String!, $days:Int!) {scorecardHistory(id:$id,options:{days:$days})}"
        }
        "CampaignHistory" => {
            "query CampaignHistory($id:String!, $days:Int!) {campaignHistory(id:$id,options:{days:$days})}"
        }
        "Radar" => {
            "query Radar {entities(filter:{kind:\"Technology\", limit:1000}) { snapshot items { id fields } } }"
        }
        "Search" => {
            "query Search($q:String!, $cursor:String) { entities(filter:{q:$q, cursor:$cursor, limit:50, fields:\"title,displayName,name,description,ownership,owner\"}) { snapshot items { id kind fields } next_cursor:nextCursor } }"
        }
        _ => return None,
    })
}

pub(crate) const ENTITIES: &str = "query($filter:ListQuery!, $relations:Boolean!) {
    result: entities(filter:$filter) {
        snapshot next_cursor:nextCursor
        items { id kind fields provenance inbound @include(if:$relations) outbound @include(if:$relations) }
    }
}";
pub(crate) const HOME: &str = "{ result: home { snapshot viewer portal teams owned read_at:readAt kinds scorecards campaigns } }";
pub(crate) const OPS: &str = "{ result: operations }";
pub(crate) const OPTIONS: &str =
    "query($name:String!, $input:String!, $entity:String!, $q:String) {
    result: actionOptions(name:$name,input:$input,entity:$entity,q:$q)
}";
pub(crate) const SCORECARDS: &str = "{ result: scorecards }";
pub(crate) const SCORECARD_VIEW: &str = "query($name:String!) {result:scorecardView(name:$name)}";
pub(crate) const SCORECARD: &str =
    "query($name:String!, $entity:String, $rule:String, $outcome:String, $level:String) {
    result: scorecard(name:$name,entity:$entity,rule:$rule,outcome:$outcome,level:$level)
}";
pub(crate) const CAMPAIGNS: &str = "{ result: campaigns }";
pub(crate) const CAMPAIGN: &str = "query($name:String!) { result:campaign(name:$name) }";
pub(crate) const ENTITY_HISTORY: &str = "query($id:String!, $options:HistoryQuery!) { result: entityHistory(id:$id, options:$options) }";
pub(crate) const SCORECARD_HISTORY: &str = "query($id:String!, $options:HistoryQuery!) { result: scorecardHistory(id:$id, options:$options) }";
pub(crate) const CAMPAIGN_HISTORY: &str = "query($id:String!, $options:HistoryQuery!) { result: campaignHistory(id:$id, options:$options) }";
pub(crate) const COLLECTIONS: &str = "{result: collections}";
pub(crate) const COLLECTION: &str =
    "query($name:String!, $page:Page!) {result: collection(name:$name,page:$page)}";
pub(crate) const DECISIONS: &str = "{result: decisions}";
pub(crate) const DECISION_HISTORY: &str = "query($id:String!) {result: decisionHistory(id:$id)}";

pub(crate) const REPORT: &str = "query($partial:Boolean!, $children:String) {result:report(partial:$partial, children:$children)}";
pub(crate) const CHILD: &str = "query($key:String!) {result:reportChild(key:$key)}";
pub(crate) const DERIVED: &str = "{result:derived}";

pub(crate) const ACTIONS: &str = "query($entity:String) {result: actions(entity:$entity)}";
pub(crate) const RUNS: &str =
    "query($entity:String, $state:String) {result: runs(entity:$entity,state:$state)}";
pub(crate) const RUN: &str = "query($id:String!) {result: run(id:$id)}";
pub(crate) const CONNECTORS: &str = "{result: connectors}";
pub(crate) const INBOX: &str = "query($unread:Boolean!, $before:Int, $limit:Int) { result: notifications(unread:$unread,before:$before,limit:$limit) }";
pub(crate) const UNREAD: &str = "{result: unread}";
pub(crate) const SETTINGS: &str = "{result: notificationSettings}";
