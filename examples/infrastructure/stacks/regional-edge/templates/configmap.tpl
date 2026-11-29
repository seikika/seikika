apiVersion: v1
kind: ConfigMap
metadata:
  name: regional-edge
  labels:
    owner: {{ .Values.owner | quote }}
data:
  region: west
