import * as React from "react";
import { Button } from "antd";
import { HistoryExercise } from "../types";

const formatDate = (value?: number | string) => {
  if (!value) return "";

  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return "";

  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");

  return `${year}-${month}-${day}`;
};

export const HistoryCard = (props: {
  onClick?: () => void | undefined;
  data: HistoryExercise[];
  goExercise: (data: HistoryExercise) => void;
}) => {
  const { onClick, data, goExercise } = props;

  const unfinished = data.find((item) => item?.status == 0);

  return (
    <div className="history-card-compact">
      <div className="history-card-head">
        <span className="history-card-title">练习记录</span>
        <Button
          size="small"
          type="text"
          style={{ fontSize: 11, opacity: 0.72, padding: "0 6px" }}
          onClick={onClick}
        >
          最近15条 ›
        </Button>
      </div>
      {unfinished?.status == 0 && unfinished?.sheet?.type <= 3 ? (
        <div className="history-card-recent">
          <div className="history-card-meta">
            <div className="history-card-name" title={unfinished?.sheet?.name}>
              {unfinished?.sheet?.name}
            </div>
            <div className="history-card-date">
              {formatDate(unfinished?.createdTime)}
            </div>
          </div>
          <Button
            size="small"
            onClick={() => {
              goExercise(unfinished);
            }}
          >
            继续
          </Button>
        </div>
      ) : null}
    </div>
  );
};
