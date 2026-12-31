# A page of links

Adds a page of links to the portal's menu, for the tools and sites that the catalog does not hold. It is the
counterpart of the tools page of Backstage’s Explore plugin. The links are settings, so nobody writes code. It
holds a page and no standards.

```yaml
include:
  - package: github:seikika/seikika/packages/tools/links@REVISION
    with:
      title: Tools
      links:
        - {title: Status page, url: "https://status.example.com", about: What customers see, group: Operate}
        - {title: Handbook, url: "https://handbook.example.com", about: How we work}
```

Replace `REVISION` with the full ID of the commit you reviewed, run `seikika install` and `seikika validate`, then
restart the portal. The page is in the menu, at `#page/links`. Every signed-in reader sees each link. A link that
does not start with `http` or `https` is left out.

The page is JavaScript that runs as the reader, like the portal’s own. Review [`ui/links.js`](ui/links.js) before
you install it. [Write a page of your own](https://seikika.com/next/authors/portal-components/)
