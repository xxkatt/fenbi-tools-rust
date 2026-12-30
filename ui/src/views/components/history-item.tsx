import { Button, Flex } from "antd";
import * as React from "react";
import * as dayjs from "dayjs";
import { useNavigate } from "react-router-dom";
import { HistoryExercise } from "../types";

export const HistoryItem = (props: {
  data: HistoryExercise;
  goExercise: (data: HistoryExercise) => void;
}) => {
  const { data, goExercise } = props;

  const navigate = useNavigate();

  return (
    <div className="history-list-item">
      <Flex justify="space-between" align="center" gap={8}>
        <div style={{ minWidth: 0, flex: 1 }}>
          <p>{data?.sheet?.name}</p>
          <p className="history-item-meta">
            {data?.sheet?.type == 1 ? "试卷" : "练习"} ·{" "}
            {dayjs(data?.createdTime).format("YYYY-MM-DD")} · 对{" "}
            {data?.correctCount}/{data?.questionCount}
          </p>
        </div>
        <Button
          size="small"
          onClick={() => {
            if (data?.status == 1) {
              navigate("/answer", {
                state: {
                  id: data?.id,
                  combineKey: data?.key,
                  type: data?.sheet?.type,
                },
              });
              return;
            }
            goExercise(data);
          }}
        >
          {data?.status == 1 ? "解析" : "继续"}
        </Button>
      </Flex>
    </div>
  );
};
