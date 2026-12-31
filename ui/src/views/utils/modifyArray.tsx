import { Button } from "antd";
import { DataNode } from "antd/es/tree";
import * as React from "react";
import { CacheData, CategoryNode } from "../../shared/types";

type NormalizedCategoryNode = CategoryNode & {
  children: CategoryNode[];
  count: number;
  answerCount: number;
};

const normalizeNode = (item: CategoryNode): NormalizedCategoryNode => {
  const children = Array.isArray(item.children)
    ? item.children
    : Array.isArray(item.childrenLabels)
      ? item.childrenLabels
      : [];
  const count = item.count ?? item?.labelMeta?.paperCount ?? 0;
  const answerCount = item.answerCount ?? 0;
  return {
    ...item,
    children,
    count,
    answerCount,
  };
};

export const modifyArrayToTree = (
  arr: CategoryNode[],
  cacheResult: CacheData = {},
  callback?: (item: CategoryNode, cacheResult: CacheData) => void,
): DataNode[] => {
  if (!Array.isArray(arr)) return [];
  const keypointIds = Array.isArray(cacheResult?.keypointIds)
    ? cacheResult.keypointIds
    : [];

  return arr.map((rawItem) => {
    const item = normalizeNode(rawItem);
    const isContinue = keypointIds.includes(item.id);

    const actionBtn = (
      <Button
        size="small"
        type="text"
        className="tree-row-action"
        onClick={(e) => {
          e.stopPropagation();
          callback && callback(item, cacheResult);
        }}
      >
        {isContinue ? "继续" : "练习"}
      </Button>
    );

    const title = (
      <div className="tree-row-flex">
        <span className="tree-row-name" title={`${item.name} (${item.answerCount}/${item.count})`}>
          {item.name}
          <span className="tree-row-count">
            {item.answerCount}/{item.count}
          </span>
        </span>
        {actionBtn}
      </div>
    );

    const node: DataNode = {
      title,
      key: item.id,
    };

    if (item.children.length > 0) {
      node.children = modifyArrayToTree(
        item.children,
        cacheResult,
        callback,
      );
    }

    return node;
  });
};
