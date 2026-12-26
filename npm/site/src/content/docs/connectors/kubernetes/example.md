---
title: Worked example — Find a workload that keeps restarting
description: "A service owner finds why a component's workload keeps restarting, from its Backstage annotation to the exit code."
sidebar:
  label: Worked example
  order: 3
---

A service owner hears that payments settle late. The catalog says that the service is in production. Which of its workloads is broken, and what should the owner look at first?

## What the operator connects

The operator gives the connector the cluster’s address and a token that can only list workloads. The `payments` component already has the annotation `backstage.io/kubernetes-id: payments`, and its workloads have the matching label. The example portal shows those workloads on the component’s page. It also maps each workload to an entity, so that a Runtime scorecard can check it. [Configuration reference](/connectors/kubernetes/reference/) · [Example manifest](https://github.com/seikika/seikika/blob/main/examples/kubernetes/seikika.yaml)

## Read the result

From the Seikika source checkout, replay the fixture. It holds what the connector read from a local k3s 1.34 cluster, so it needs no cluster.

```sh
seikika report examples/kubernetes --fixtures -o html --out kubernetes-report.html
```

Open the report, choose **payments-worker** under Workload, and open **Runtime**. **Runs** fails, and its evidence says that the container keeps exiting and last exited with code 3. **payments-api** reaches bronze: it runs, but its image is a tag instead of a digest.

![The payments-worker workload's Runtime scorecard in the Seikika fixture report: Runs fails with a crash loop that last exited with code 3](/connectors/screens/kubernetes.png)

## See it on the component

The component’s page needs a served portal. The acceptance script serves the example over a stand-in API server and checks what each component shows. Build the workspace first with `cargo build`.

```sh
scripts/kubernetes-acceptance.sh
```

It ends with `Kubernetes acceptance: all checks passed`. To use your own cluster and open the page in a browser, follow [the example’s instructions](https://github.com/seikika/seikika/blob/main/examples/kubernetes/README.md#use-a-cluster).

The owner now knows which workload fails and that the program itself exits. The next step is its log. On the component’s page, the owner opens **Events, CPU and memory, and logs** under payments-worker and selects **Show** beside the container. In your own portal, logs are off until you [allow them](/operators/kubernetes/#let-people-read-logs).

[Show workloads in your portal](/operators/kubernetes/) · [Connector overview](/connectors/kubernetes/)
