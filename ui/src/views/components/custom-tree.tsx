import { Tree } from "antd";
import { DataNode } from "antd/es/tree";
import * as React from "react";
import { DownOutlined } from "@ant-design/icons";

export function CustomTree({ treeData }: { treeData: DataNode[] }) {
  const [expandedKeys, setExpandedKeys] = React.useState<React.Key[]>([]);

  const onSelect = (_keys: React.Key[], selectedNodes: { node?: DataNode }) => {
    const key = selectedNodes.node?.key;
    if (!selectedNodes?.node?.children) return;

    setExpandedKeys((prev) => {
      if (prev?.includes(key)) {
        return prev.filter((k) => k !== key);
      }
      return [...prev, key];
    });
  };

  return (
    <Tree
      blockNode
      showIcon
      switcherIcon={<DownOutlined />}
      treeData={treeData}
      style={{ width: "100%" }}
      onSelect={onSelect}
      expandedKeys={expandedKeys}
      onExpand={(keys) => setExpandedKeys(keys)}
    />
  );
}
